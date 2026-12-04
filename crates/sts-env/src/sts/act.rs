//! The act and run episodes (M3 track G2, M5 track R; DESIGN §6, §7.7; notes/archive/m3.review.md items 1
//! and 3): an act episode is a scenario row (or a sampler's loadout) played from its combat to the
//! end of its act, or, for a fraction of the episodes, Act 1 from Neow; a run episode is the same
//! start played on through the act transitions to the run's end.
//!
//! - **The node rule** ([`start_act_in`], the oracle's `scenario::start_node` and `sts-diff
//!   --run-rows`): the row's seed's run is built (`Game::new_run` at the row's level, then for a
//!   row of Act 2 or 3 the later acts in order without play, `dungeons::build_acts_through`, as
//!   the act start builds them), and the combat is entered at the first node of the act's map row
//!   `floor - first_floor(act)` (x ascending) whose room class is the row's, else the nearest row
//!   with one (the lower one first) with the row's `floor` adjusted to it; a map with no node of
//!   the class at all puts the encounter in a monster room (`eliteTrigger` then false); a boss
//!   row takes the map's boss node. Then the SetupOp's steps as `spec::start_combat_in` runs them
//!   (`stop = act_end` or `none`, `firstRoomChosen`, one path entry), so every act start is the
//!   oracle's `scenario` with that `stop` and the same `node`, and an exported episode replays in
//!   lockstep.
//! - **Neow starts** ([`neow_start`]; `StsConfig::neow_fraction`): that fraction of the episodes,
//!   chosen by the episode seed on a stream of the env's own, start as `Game::new_run` (the
//!   starter deck at Neow's room; the level drawn as the other samplers draw theirs).
//! - **The end of an act episode** is the engine's `ACT_END` (after the boss relic screen; the
//!   env's `Outcome::ActEnd`, `ep_stats.win` 1, `events.victory` 1) or `DEATH`. **A run episode**
//!   (`stop = none`, M5) crosses every `ACT_END` (the engine builds the next act at the
//!   transition) and ends at the run's `VICTORY` (the VictoryRoom after the Act-3 boss, after
//!   both at A20: `Outcome::Victory`, `ep_stats.win` 1, `events.victory` 1) or `DEATH`; a later
//!   act's content that is not ported (exact content), or a later act the content mask closes,
//!   ends it `UNIMPLEMENTED` there. The decision cap, the turn cap and the stall rule apply per
//!   combat as in a combat episode (`combat_turn` is 0 out of combat, so the turn count and the
//!   stall signature start afresh at each fight); the decision cap counts the whole episode.

use crate::seed::{SplitMix, splitmix64};
use sts_engine::content::ContentMask;
use sts_engine::game::{Game, Stop};
use sts_engine::rooms::RoomClass;
use sts_engine::spec::{
    CombatSpec, SpecError, SpecRoom, act_start_run, first_floor, setup_and_enter,
};
use sts_engine::trace::TraceOpts;

/// What an episode is (`StsConfig::episode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Episode {
    /// One combat, terminal when it ends (`stop = combat_end`; the default: every observation
    /// of a combat episode is what it was before the act episodes existed).
    #[default]
    Combat,
    /// The combat and the rest of its act (`stop = act_end`), or Act 1 from Neow
    /// (`StsConfig::neow_fraction`).
    Act,
    /// The combat and the rest of the run (`stop = none`, M5), or the whole run from Neow
    /// (`StsConfig::neow_fraction`): `ACT_END` is not terminal; the run ends at `VICTORY` or
    /// `DEATH`.
    Run,
}

impl Episode {
    pub const fn name(self) -> &'static str {
        match self {
            Episode::Combat => "combat",
            Episode::Act => "act",
            Episode::Run => "run",
        }
    }

    /// Parses the config value (`"combat"`, `"act"`, `"run"`).
    pub fn parse(s: &str) -> Result<Episode, String> {
        match s {
            "combat" => Ok(Episode::Combat),
            "act" => Ok(Episode::Act),
            "run" => Ok(Episode::Run),
            other => Err(format!(
                "episode {other:?}: expected \"combat\", \"act\" or \"run\""
            )),
        }
    }

    /// Where the engine stops an episode of this kind: `combat_end`, `act_end` or `none`.
    pub const fn stop(self) -> Stop {
        match self {
            Episode::Combat => Stop::CombatEnd,
            Episode::Act => Stop::ActEnd,
            Episode::Run => Stop::Never,
        }
    }

    /// Whether the episode plays out of combat (an act or a run): its observation writes the run's
    /// tables (the map, the options, the meta scalars) and its events the run's deltas.
    pub const fn plays_on(self) -> bool {
        !matches!(self, Episode::Combat)
    }
}

/// Salt of the Neow-start draw (a stream of the env's own, separate from every game stream and
/// from the samplers' and the potions').
pub const NEOW_SALT: u64 = 0x6e65_6f77_5f73_7472; // "neow_str"

/// Whether the act episode of `seed` starts at Neow: a uniform draw in `[0, 1)` from the
/// episode seed is below `fraction` (so `0.0` never, `1.0` always). The draw is a function of the
/// seed alone, so the same seed makes the same choice under every config with that fraction.
pub fn neow_start(fraction: f32, seed: u64) -> bool {
    if fraction <= 0.0 {
        return false;
    }
    let x = SplitMix(splitmix64(seed ^ NEOW_SALT)).next_u64();
    // 53 random bits as a double in [0, 1).
    let u = (x >> 11) as f64 / (1u64 << 53) as f64;
    u < fraction as f64
}

/// `spec` played as an act or a run (the module docs) up to `stop` (`ActEnd` or `Never`): sets
/// `spec.stop`, `spec.node` and, by the node rule, possibly `spec.floor` and `spec.room`, builds
/// the run (and, for a spec of Act 2 or 3, its later acts) and enters the node. Refuses what
/// `spec::start_combat_in` refuses (a spec the content mask refuses, a mask that closes an act the
/// start builds, an invalid spec) with the same errors.
pub fn start_act_in(
    spec: &mut CombatSpec,
    content: Option<&ContentMask>,
    stop: Stop,
    trace: TraceOpts,
) -> Result<Game, SpecError> {
    debug_assert!(stop != Stop::CombatEnd, "an act start plays on");
    spec.stop = stop;
    spec.node = None;
    if let Some(r) = content.and_then(|m| m.spec_refusal(spec)) {
        return Err(SpecError::Unsupported(r));
    }
    // The run's dungeon under the mask (the O9 filter points), at the row's level, as
    // `start_combat_in` builds an act start's (`spec::act_start_run`; protocol.md §4.5: the map's
    // elite count depends on the level, so the node rule must read the same map the replay
    // builds); a row of Act 2 or 3 builds the later acts after it, in order and without play, an
    // Act-4 rest row TheEnding too, and a row's final act and keys (HL-ENG) are set first.
    let g = act_start_run(spec, content);
    if let Some(e) = &g.error {
        return Err(SpecError::Unsupported(format!("{e:?}")));
    }
    // The boss node, or TheEnding's rest site (HL-ENG), needs no rule.
    if spec.room != SpecRoom::Boss && spec.room != SpecRoom::Rest {
        // `DungeonMap::start_node` takes Act 1's floor numbering (row = floor - 1).
        let first = first_floor(spec.act);
        let act_floor = spec.floor - first + 1;
        let class = spec.room.new_room().class;
        let (x, y) = match g.map.start_node(act_floor, class) {
            Some(n) => n,
            None => {
                // No node of the class on the map (an elite row on a map with no elite room):
                // a monster room, the encounter kept.
                spec.room = SpecRoom::Monster;
                g.map
                    .start_node(act_floor, RoomClass::MonsterRoom)
                    .ok_or_else(|| {
                        SpecError::Unsupported(format!(
                            "seed {}: a map without a monster room",
                            spec.seed
                        ))
                    })?
            }
        };
        spec.floor = y + first;
        spec.node = Some((x, y));
    }
    spec.validate()?;
    Ok(setup_and_enter(g, spec, content, trace))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neow_fraction_is_a_rate_over_seeds() {
        assert!(!neow_start(0.0, 7));
        assert!(neow_start(1.0, 7));
        let n = 20_000u64;
        let k = (0..n).filter(|&s| neow_start(0.15, s)).count() as f64 / n as f64;
        assert!((k - 0.15).abs() < 0.01, "{k}");
        // A function of the seed alone: the same seed decides alike for a larger fraction.
        for s in 0..2000u64 {
            if neow_start(0.1, s) {
                assert!(neow_start(0.3, s));
            }
        }
    }

    #[test]
    fn episode_names_round_trip() {
        for e in [Episode::Combat, Episode::Act, Episode::Run] {
            assert_eq!(Episode::parse(e.name()), Ok(e));
            assert_eq!(e.plays_on(), e.stop() != Stop::CombatEnd);
        }
        assert!(Episode::parse("runs").is_err());
        assert_eq!(Episode::Run.stop(), Stop::Never);
    }
}
