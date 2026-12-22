//! Env-level configuration (game-independent). Game content settings live in the game's own
//! `EnvGame::Config`.

use crate::schema::{DECISION_KIND_COUNT, DecisionKind, E_DECISION_KIND};
use std::path::PathBuf;

/// Who decides at a decision kind (DESIGN §7.3 AutoConfig).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AutoPolicy {
    /// The agent decides; decisions with a single legal option still auto-apply when
    /// `single_legal_auto` is on (§7.3).
    Agent,
    /// Uniform over legal actions, from the env's seeded auto-policy stream (separate from
    /// every game stream).
    Random,
    /// The lowest legal index.
    FirstLegal,
}

impl AutoPolicy {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "agent" => Ok(AutoPolicy::Agent),
            "random" => Ok(AutoPolicy::Random),
            "firstlegal" | "first_legal" => Ok(AutoPolicy::FirstLegal),
            // Heuristic(name) and Coverage arrive with the real engine (M3); refuse them now
            // rather than silently acting as Agent.
            other => Err(format!(
                "auto policy {other:?} is not available (have: Agent, Random, FirstLegal)"
            )),
        }
    }
}

/// Parses a decision-kind name (`"MAP"`, `"hand_select"`, …) to its code.
pub fn decision_kind_code(name: &str) -> Result<usize, String> {
    let up = name.to_ascii_uppercase();
    E_DECISION_KIND
        .values
        .iter()
        .position(|v| *v == up)
        .ok_or_else(|| format!("unknown decision kind {name:?}"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvConfig {
    /// Truncate after this many applied actions (agent + auto) in an episode (§7.7).
    pub decision_cap: u32,
    /// Truncate once the current combat's turn counter ([`crate::EnvGame::combat_turn`])
    /// exceeds this: combats have a turn cap (§0 (d), §7.7).
    pub turn_cap: u32,
    /// The no-forward-progress rule (§7.7, the user's decision of 2026-10-02; 0 = off, the
    /// default): once the combat's progress signature ([`crate::EnvGame::progress_signature`],
    /// read at the start of each player turn) has not changed for this many turns, the env ends
    /// the combat as a loss (`STALLED`). The turn cap stays the final backstop.
    pub stall_turns: u32,
    /// The stall rule counts the turns since the last **new best** instead of the last change
    /// (the user's decision of 2026-10-07; off by default): a turn start is progress only when the
    /// summed HP of the non-gone monsters is below its minimum so far in the combat, the set of
    /// monsters changed, the player's HP is below its minimum so far or max HP above its maximum,
    /// or block (capped at 300) or Strength (capped at 50) is above its maximum so far
    /// ([`crate::EnvGame::progress_best`]). An HP that oscillates (a boss's Regenerate against
    /// chip damage), block that wobbles below 300 and Strength that grows without use no longer
    /// reset the count. The revive fights ([`crate::EnvGame::revive_fight`]) keep the
    /// change-based count.
    pub stall_best: bool,
    /// The turn cap of the revive fights (Awakened One, 3 Darklings: their rebirth and Regrow pass
    /// through 0 HP, so no monster-HP baseline holds there; the user's decision of 2026-10-07; 0 =
    /// off, the default): their combat ends at the first decision of turn
    /// `min(revive_turn_cap, turn_cap) + 1` as a loss, terminated with outcome `TURN_CAP` and the
    /// HP columns of a death, whatever `caps_lose` says (so a turn cap below it, the Ironclad's
    /// run cap 30 since 2026-10-12, ends a revive fight as a loss too, never as a truncation; a
    /// run turn cap above it, the Silent's since 2026-12-15, `sts::run_turn_cap`, leaves these
    /// fights to this cap).
    pub revive_turn_cap: u32,
    /// The within-turn no-progress guard (the user's decision of 2026-10-07; 0 = off, the
    /// default): once this many consecutive plays (PLAY and USE_POTION at COMBAT_TURN decisions;
    /// a play's hand and grid selections are not plays) in one player turn have left the
    /// progress signature ([`crate::EnvGame::progress_signature`], the stall rule's) unchanged,
    /// the env ends the combat as a loss (`STALLED`, as the stall rule does). It catches the
    /// loops that never end a turn (Hex + Medical Kit + Dark Embrace playing Dazed at 0 energy;
    /// Blue Candle + Necronomicurse + Tungsten Rod), which the turn-counting rule cannot see.
    pub turn_stall_plays: u32,
    /// The play cap after a spent Invincible (the user's rule of 2026-12-17; 0 = off, the
    /// default): from the first COMBAT_TURN decision of a player turn at which a living
    /// monster's Invincible is spent (its amount 0: no more damage can land on it this turn)
    /// and the player's block covers the most the monsters' moves can display against the
    /// player ([`crate::EnvGame::invincible_spent_covered`]), at most this many more card plays
    /// (PLAY at COMBAT_TURN decisions) are legal in that turn; after them END_TURN is the only
    /// legal action at the turn's COMBAT_TURN decisions. A legality mask, not an end: no
    /// outcome, no loss (`crate::slot`'s module docs "The play cap after a spent Invincible").
    pub invincible_turn_plays: u32,
    /// The hard cap on a turn's cards (the user's rule of 2026-12-17; 0 = off, the default):
    /// once the game's count of the cards played this turn
    /// ([`crate::EnvGame::cards_played_this_turn`]: the observation's
    /// `scalars.cards_played_this_turn`, the game's own list, a played copy included) is at
    /// least this number, END_TURN is the only legal action at the turn's COMBAT_TURN
    /// decisions, whatever the fight. A legality mask, as [`Self::invincible_turn_plays`]:
    /// no outcome, no loss (`crate::slot`'s module docs "The hard cap on a turn's cards").
    pub turn_card_plays: u32,
    /// The two play caps above are computed and counted as they are, but mask nothing (off by
    /// default): where one would leave END_TURN alone, [`crate::slot::EnvSlot::play_capped`] says so and
    /// the mask stays the game's. For the bridge alone (the real game): a human who plays with the
    /// advisor is never cut short, and at the network's own decisions the bridge plays the END_TURN.
    pub play_caps_hold: bool,
    /// Caps cost a death (the user's decision of 2026-10-07; off by default): a turn-cap or
    /// decision-cap end is **terminated** (its outcome `TURN_CAP` or `DECISION_CAP` kept) and
    /// scored as a death in the HP columns (the remaining HP added to `events.hp_lost`,
    /// `ep_stats.hp` 0), as `STALLED` is, instead of a truncation: reaching a cap is then never
    /// cheaper than dying, under any reward.
    pub caps_lose: bool,
    /// Per decision kind.
    pub auto: [AutoPolicy; DECISION_KIND_COUNT],
    /// Single-legal auto-apply (§7.3): at COMBAT_TURN over the full mask (a lone END_TURN
    /// auto-applies); elsewhere ignoring potion verbs, except DISCARD_POTION while an item is
    /// blocked only by full potion slots.
    pub single_legal_auto: bool,
    /// Write the final observation of every done episode, not only truncated ones.
    pub final_obs_all_done: bool,
    /// Return an error from `step` (no env mutated) instead of flagging `ILLEGAL_ACTION`.
    /// Default: on in debug builds, off in release builds (§7.2 "Debug builds raise").
    pub raise_on_illegal: bool,
    /// Compute `hand_dmg` (else −1).
    pub hand_dmg: bool,
    /// Progress guard: an auto chain longer than this is an engine error.
    pub max_auto_chain: u32,
    /// Consecutive episodes an env may skip while starting one, because they ended before
    /// their first agent decision or panicked, before it reports itself broken.
    pub max_start_attempts: u32,
    /// Where ENGINE_ERROR repros go (`None` = keep only the counter).
    pub crash_dir: Option<PathBuf>,
}

impl EnvConfig {
    /// Rejects values no episode could satisfy, and configs where the agent never decides.
    pub fn validate(&self) -> Result<(), String> {
        // Every episode starts with no actions taken at turn 1 of its first combat; smaller
        // caps would end it before its first decision.
        if self.decision_cap == 0
            || self.turn_cap == 0
            || self.max_auto_chain == 0
            || self.max_start_attempts == 0
        {
            return Err(
                "decision_cap, turn_cap, max_auto_chain and max_start_attempts must be >= 1".into(),
            );
        }
        let agent_decides = self
            .auto
            .iter()
            .enumerate()
            .any(|(k, p)| k != DecisionKind::Terminal as usize && *p == AutoPolicy::Agent);
        if !agent_decides {
            return Err(
                "every decision kind is automatic, so no episode would ever reach an \
                        agent decision; leave at least one kind to the agent"
                    .into(),
            );
        }
        Ok(())
    }

    /// This config as one episode plays it on its own slot (`EnvEpisode`, the export, the
    /// replays): one start attempt (a start that ends before its first agent decision is the
    /// caller's failure, not a skip to the next seed), illegal actions refused before the step,
    /// no crash repros.
    pub fn episode(&self) -> Self {
        Self {
            max_start_attempts: 1,
            raise_on_illegal: true,
            crash_dir: None,
            ..self.clone()
        }
    }
}

impl Default for EnvConfig {
    fn default() -> Self {
        Self {
            decision_cap: 6000,
            turn_cap: 200,
            stall_turns: 0,
            stall_best: false,
            revive_turn_cap: 0,
            turn_stall_plays: 0,
            invincible_turn_plays: 0,
            turn_card_plays: 0,
            play_caps_hold: false,
            caps_lose: false,
            auto: [AutoPolicy::Agent; DECISION_KIND_COUNT],
            single_legal_auto: true,
            final_obs_all_done: false,
            raise_on_illegal: cfg!(debug_assertions),
            hand_dmg: true,
            max_auto_chain: 100_000,
            max_start_attempts: 1000,
            crash_dir: None,
        }
    }
}
