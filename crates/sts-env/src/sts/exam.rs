//! The Act-2 exam (docs/research/2026-10-06-act2-exam-handoff.md; notes/design.md "The Act-2 exam
//! (2026-10-06)"): a training construct of the env, never of the engine's screens (the
//! CommunicationMod bridge never sees it). With [`ExamConfig`] on, an act episode's `ACT_END`
//! (after the boss relic and whatever it required) is not terminal: the env applies the next
//! act's `dungeonTransitionSetup` to the live game, the engine's literal port
//! (`abstract_dungeon::dungeon_transition_setup`, J:dungeons/AbstractDungeon.java:2683-2732, in
//! Java's order: `actNum++`, the `cardRng` counter snapped up to 250/500/750, the path and lists
//! cleared, `EventHelper.resetProbabilities`, `blizzardPotionMod = 0`, then the ascension rule's
//! heal; the floor-0 branch cannot run on floor 17), reads the
//! run's state into a fresh `CombatSpec` ([`exam_spec`]) and starts it with `start_combat_in`
//! (`stop = combat_end`): an elite fight on Act 2's floor 18, the encounter drawn uniformly over
//! the configured ones from a salted hash of the game's seed ([`draw_encounter`]). The exam's win
//! ends the episode with `COMBAT_WON` (the win: `events.victory`, `ep_stats.win`), a death with
//! `DEATH`.
//!
//! - **The draw** is a function of `Game::seed`, so a determinized world (whose seed is the
//!   determinizer's fresh `S_D`) draws again: the search cannot learn the true world's elite
//!   from the draw, and the policy sees the elite only once the fight starts.
//! - **What the exam shows of the transition:** its spec's `cardRng` counter is the snapped one
//!   and its `blizzardPotionMod` 0; the scenario's dungeon has the reset `?` chances (its own
//!   `dungeonTransitionSetup` reset them), so the history scalars (43-47) at the exam's first
//!   decision are what the game shows on floor 18 before any `?` roll; `cardBlizzRandomizer`
//!   carries over, as in the game.
//! - **The spec** carries everything a combat reads from the run: the deck (ids, upgrades,
//!   `misc`, the save file's three numbers), the relics in order with their counters, flags and
//!   bottled cards, the potions and slots, HP (after the heal) and max HP, gold, the energy and
//!   hand size, the level and the seven run-level stream counters; `blizzard_potion_mod` 0 (the
//!   transition's reset). What it cannot carry (the module's departures, notes/design.md): a
//!   relic field set at acquisition that no later code reads (Pandora's Box's `count`), a
//!   bottled card that left the deck (`DeckCard::Held`: the relic's `card` is then lost; no
//!   combat reads it), TheCity's constructor draws (its lists on `monsterRng`, its map), and the
//!   dungeon itself (the scenario's Exordium).
//! - **The export** of an exam episode is two lines: the act line as without the exam (ending
//!   `ACT_END`), then the exam's scenario line, its spec and the inputs after the transition.

use sts_engine::game::Game;
use sts_engine::generated::ids::EncounterId;
use sts_engine::helpers::monster_helper;
use sts_engine::relics;
use sts_engine::rng::Stream;
use sts_engine::spec::{CombatSpec, DeckEntry, RUN_LEVEL_STREAMS, RelicEntry, SpecRoom};

use crate::seed::{SplitMix, splitmix64};
use sts_engine::canonical::fields::DeckCard;
use sts_engine::game::Stop;

/// The exam's floor: Act 2's first map row (`spec::first_floor(2)`).
pub const EXAM_FLOOR: i32 = 18;
/// The exam's act.
pub const EXAM_ACT: i32 = 2;

/// Salt of the encounter draw (a stream of the env's own, separate from every game stream and
/// from the samplers', the potions' and the Neow starts').
pub const EXAM_SALT: u64 = 0x6578_616d_5f65_6e63; // "exam_enc"

/// How the run heals into the exam (`"heal"` in the config).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ExamHeal {
    /// `dungeonTransitionSetup`'s rule (J:dungeons/AbstractDungeon.java:2704-2708): from A5
    /// `heal(MathUtils.round((maxHealth - currentHealth) * 0.75F))`, else `heal(maxHealth)`.
    #[default]
    Ascension,
}

impl ExamHeal {
    pub const fn name(self) -> &'static str {
        match self {
            ExamHeal::Ascension => "ascension",
        }
    }

    pub fn parse(s: &str) -> Result<ExamHeal, String> {
        match s {
            "ascension" => Ok(ExamHeal::Ascension),
            other => Err(format!("exam heal {other:?}: expected \"ascension\"")),
        }
    }
}

/// `StsConfig::exam`: the exam's elite encounters (drawn uniformly) and its heal.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExamConfig {
    pub encounters: Vec<EncounterId>,
    pub heal: ExamHeal,
}

impl ExamConfig {
    /// The handoff's three Act 2 elites (Book of Stabbing, Gremlin Leader, the Slavers), once
    /// they are ported (Track P).
    pub fn act2_elites() -> ExamConfig {
        ExamConfig {
            encounters: vec![
                EncounterId::BookOfStabbing,
                EncounterId::GremlinLeader,
                EncounterId::Slavers,
            ],
            heal: ExamHeal::Ascension,
        }
    }

    /// Refuses a config no exam could start from: no encounter, or one the engine does not
    /// implement.
    pub fn validate(&self) -> Result<(), String> {
        if self.encounters.is_empty() {
            return Err("exam: encounters must not be empty".into());
        }
        if self.encounters.len() > 64 {
            return Err(format!(
                "exam: {} encounters (at most 64)",
                self.encounters.len()
            ));
        }
        for e in &self.encounters {
            if !monster_helper::is_implemented(*e) {
                return Err(format!("exam: encounter {:?} is not ported", e.java_id()));
            }
        }
        Ok(())
    }
}

/// The exam's encounter for a game of seed `seed` (`Game::seed`): uniform over `encounters`,
/// from a salted SplitMix of the seed.
pub fn draw_encounter(encounters: &[EncounterId], seed: i64) -> EncounterId {
    let mut r = SplitMix(splitmix64(seed as u64 ^ EXAM_SALT));
    encounters[r.below(encounters.len() as u64) as usize]
}

/// Writes into `spec` (its buffers reused) the exam's CombatSpec read from `g`, the run at its
/// act's end after the transition's heal: the module docs say what it carries.
pub fn exam_spec(g: &Game, encounter: EncounterId, spec: &mut CombatSpec) {
    // Every field by name, without `..`: a field added to `CombatSpec` and not written here
    // fails to compile, so the exam cannot drop it silently (it played an Ironclad once a spec
    // gained `character`: the multi-character port's audit, F5).
    let CombatSpec {
        seed,
        act,
        floor,
        room,
        encounter: spec_encounter,
        hp,
        max_hp,
        gold,
        energy_master,
        master_hand_size,
        deck,
        relics,
        potion_slots,
        potions,
        rng_counters,
        card_blizz_randomizer,
        blizzard_potion_mod,
        ascension,
        stop,
        node,
        survival,
        final_act,
        character,
    } = spec;
    *seed = g.seed;
    *act = EXAM_ACT;
    *floor = EXAM_FLOOR;
    *room = SpecRoom::Elite;
    *spec_encounter = encounter;
    *hp = g.player.c.hp;
    *max_hp = g.player.c.max_hp;
    *gold = g.player.c.gold;
    *energy_master = g.player.energy_master;
    *master_hand_size = g.player.master_hand_size;
    deck.clear();
    deck.extend(g.player.master_deck.iter().map(|c| DeckEntry {
        id: c.id,
        upgrades: c.times_upgraded,
        misc: c.misc,
    }));
    relics.clear();
    for (i, r) in g.player.relics.iter().enumerate() {
        // The bottled card's deck index while it is in the deck (`DeckCard::Master`).
        let card = match relics::deck_card(g, i) {
            DeckCard::Master(uid) => g
                .player
                .master_deck
                .iter()
                .position(|c| c.uid == uid)
                .map(|k| k as i32),
            DeckCard::None | DeckCard::Held(_) => None,
        };
        relics.push(RelicEntry {
            id: r.id,
            counter: Some(r.counter),
            used_up: Some(r.used_up),
            grayscale: Some(r.grayscale),
            card,
        });
    }
    *potion_slots = g.player.potion_slots;
    potions.clear();
    potions.extend(g.player.potions.iter().map(|p| p.as_ref().map(|p| p.id)));
    for (k, s) in RUN_LEVEL_STREAMS.iter().enumerate() {
        rng_counters[k] = g.rng.get(*s).counter;
    }
    debug_assert_eq!(RUN_LEVEL_STREAMS[3], Stream::CardRng);
    *card_blizz_randomizer = g.rng.card_blizz_randomizer;
    *blizzard_potion_mod = g.rng.blizzard_potion_mod;
    *ascension = g.ascension_level;
    *stop = Stop::CombatEnd;
    *node = None;
    // A combat scenario of the run: never a survival episode, and the exam is refused with the
    // final act (`StsConfig::validate`), so both are the starter spec's as before.
    *survival = false;
    *final_act = None;
    // The run's class (`Player::class`): its card pools, relic lists and potion pool.
    *character = g.player.class;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_draw_is_uniform_and_a_function_of_the_seed() {
        let encs = [
            EncounterId::GremlinNob,
            EncounterId::Lagavulin,
            EncounterId::Sentries3,
        ];
        let mut n = [0u32; 3];
        for s in 0..30_000i64 {
            let e = draw_encounter(&encs, s.wrapping_mul(0x9e37_79b9_7f4a_7c15u64 as i64));
            n[encs.iter().position(|&x| x == e).unwrap()] += 1;
            assert_eq!(
                e,
                draw_encounter(&encs, s.wrapping_mul(0x9e37_79b9_7f4a_7c15u64 as i64))
            );
        }
        for k in n {
            assert!((9_500..10_500).contains(&k), "{n:?}");
        }
        // One encounter: always it.
        assert_eq!(draw_encounter(&encs[1..2], 77), EncounterId::Lagavulin);
        // Neighbouring seeds disagree often (the salted hash, not the seed's low bits).
        let same = (0..3000i64)
            .filter(|&s| draw_encounter(&encs, s) == draw_encounter(&encs, s + 1))
            .count();
        assert!((800..1200).contains(&same), "{same}");
    }

    /// The exam's spec carries what a combat reads from the run (the module docs): read from a
    /// game set up from a rich spec, it restates that spec's deck, relics (counters, flags, a
    /// bottled card), potions, HP, gold, energy, hand size, level, stream counters and pity
    /// counter, and the game it starts holds the same deck, relics and bottled card.
    #[test]
    fn the_spec_carries_the_run() {
        use sts_engine::generated::ids::{CardId, PotionId, RelicId};
        use sts_engine::spec::start_combat;
        use sts_engine::trace::TraceOpts;
        let mut run = CombatSpec::ironclad_starter(12_345, EncounterId::JawWorm);
        run.deck[2].upgrades = 1;
        run.deck.push(DeckEntry {
            id: CardId::SearingBlow,
            upgrades: 3,
            misc: 0,
        });
        let entry = |id, counter, used_up, card| RelicEntry {
            id,
            counter,
            used_up,
            grayscale: used_up,
            card,
        };
        run.relics.push(entry(RelicId::PenNib, Some(7), None, None));
        run.relics
            .push(entry(RelicId::BottledFlame, None, None, Some(9)));
        run.relics
            .push(entry(RelicId::LizardTail, None, Some(true), None));
        run.potions[1] = Some(PotionId::FirePotion);
        (run.hp, run.max_hp, run.gold) = (53, 91, 321);
        (run.energy_master, run.master_hand_size) = (4, 7);
        run.ascension = 12;
        run.rng_counters = [3, 5, 7, 260, 11, 13, 17];
        run.card_blizz_randomizer = -7;
        let g = start_combat(&run, TraceOpts::NONE).unwrap();
        let mut x = CombatSpec::ironclad_starter(0, EncounterId::Cultist);
        exam_spec(&g, EncounterId::Lagavulin, &mut x);
        assert_eq!(
            (x.seed, x.act, x.floor, x.room, x.encounter, x.stop, x.node),
            (
                12_345,
                EXAM_ACT,
                EXAM_FLOOR,
                SpecRoom::Elite,
                EncounterId::Lagavulin,
                Stop::CombatEnd,
                None
            )
        );
        assert_eq!(x.deck, run.deck);
        let flags: Vec<_> = x.relics.iter().map(|r| (r.id, r.used_up, r.card)).collect();
        assert_eq!(
            flags,
            vec![
                (RelicId::BurningBlood, Some(false), None),
                (RelicId::PenNib, Some(false), None),
                (RelicId::BottledFlame, Some(false), Some(9)),
                (RelicId::LizardTail, Some(true), None),
            ]
        );
        assert_eq!(x.relics[1].counter, Some(7));
        assert_eq!(
            (x.potion_slots, x.potions.clone()),
            (3, run.potions.clone())
        );
        assert_eq!((x.hp, x.max_hp, x.gold), (53, 91, 321));
        assert_eq!(
            (x.energy_master, x.master_hand_size, x.ascension),
            (4, 7, 12)
        );
        for (k, s) in RUN_LEVEL_STREAMS.iter().enumerate() {
            assert_eq!(x.rng_counters[k], g.rng.get(*s).counter);
        }
        assert_eq!((x.card_blizz_randomizer, x.blizzard_potion_mod), (-7, 0));
        x.validate().unwrap();
        // The exam's game holds the run's loadout.
        let e = start_combat(&x, TraceOpts::NONE).unwrap();
        let deck = |g: &Game| -> Vec<(CardId, i32, i32, bool)> {
            g.player
                .master_deck
                .iter()
                .map(|c| (c.id, c.times_upgraded, c.misc, c.in_bottle_flame))
                .collect()
        };
        assert_eq!(deck(&e), deck(&g));
        assert!(e.player.master_deck[9].in_bottle_flame);
        assert_eq!(
            relics::deck_card(&e, 2),
            DeckCard::Master(e.player.master_deck[9].uid)
        );
        assert_eq!((e.act_num, e.floor_num, e.player.c.hp), (2, 18, 53));
    }

    #[test]
    fn heal_names_round_trip() {
        assert_eq!(
            ExamHeal::parse(ExamHeal::Ascension.name()),
            Ok(ExamHeal::Ascension)
        );
        assert!(ExamHeal::parse("full").is_err());
        assert!(
            ExamConfig {
                encounters: vec![],
                heal: ExamHeal::Ascension
            }
            .validate()
            .is_err()
        );
    }
}
