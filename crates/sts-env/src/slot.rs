//! One env: a game plus the generic episode machinery (DESIGN §8 "`EnvSlot::step` sequence").
//!
//! 1. Validate the action against the mask. If illegal: set `ILLEGAL_ACTION`, do not mutate,
//!    re-encode.
//! 2. Apply it, then run the auto chain (the game's forced actions, single-legal auto-apply,
//!    AutoConfig) until an agent decision or the end.
//! 3. `events` accumulate over the whole chain.
//! 4. If done: write `ep_stats`; for a truncation (or every done episode, if configured) write
//!    the final observation into the env's next final-pool slot and set `final_ref`; then
//!    same-step autoreset with the next seed.
//! 5. Encode the observation of the (possibly new) episode.
//!
//! **Panics.** A panic in steps 1–4 (the agent's episode) becomes `ENGINE_ERROR` for that
//! episode: truncated, final row = the last good observation, a crash repro, then the autoreset.
//! Starting an episode (step 4's autoreset, and `reset`) is isolated separately, so it never
//! rewrites the row of an episode that ended normally.
//!
//! **The no-forward-progress rule** (`EnvConfig::stall_turns`, 0 = off; DESIGN §7.7). At the
//! first decision of each player turn, the auto chain's included, the env reads the game's
//! progress signature ([`EnvGame::progress_signature`]) and counts the turns since it last
//! changed (`scalars.no_progress_turns`). When the count reaches `stall_turns` the combat ends
//! there as a loss, outcome `STALLED` (terminated): the step's `events.stalled` is 1, the player's
//! remaining HP is added to `events.hp_lost` and `ep_stats.hp` is 0, as a death would leave them
//! (`events.death` stays 0). The env ends the episode by rule: the game plays out no death, so
//! nothing that reacts to one runs. The rule is checked before the caps.
//!
//! **The new-best rule** (`EnvConfig::stall_best`, off by default; the user's decision of
//! 2026-10-07): the stall rule's count runs from the last turn start that set a new best
//! ([`EnvGame::progress_best`]: the monsters' summed HP below its minimum so far, the monster set
//! changed, the player's HP below its minimum or max HP above its maximum, block or Strength above
//! its maximum, each capped) instead of the last change; the bests live here beside the count.
//! The revive fights ([`EnvGame::revive_fight`]: Awakened One, 3 Darklings) keep the change-based
//! count and have a turn cap of their own (`EnvConfig::revive_turn_cap`): at the first decision
//! of the turn after it the combat ends terminated, outcome `TURN_CAP`, with the HP columns of a
//! death, whatever `caps_lose` says. It is checked after the stall rule and the guard, before the
//! other caps.
//!
//! **Caps cost a death** (`EnvConfig::caps_lose`, off by default). The turn cap and the decision
//! cap truncate an episode; with `caps_lose` they end it terminated instead (outcome `TURN_CAP`
//! or `DECISION_CAP`), with the HP columns of a death as STALLED has them (`events.stalled`
//! stays 0), so no reward values a cap above a death and nothing bootstraps past it.
//!
//! **The within-turn guard** (`EnvConfig::turn_stall_plays`, 0 = off; the user's decision of
//! 2026-10-07). The turn-counting rule never sees a loop that never ends its turn (Hex + Medical
//! Kit + Dark Embrace playing Dazed at 0 energy; Blue Candle + Necronomicurse + Tungsten Rod). So
//! at every COMBAT_TURN decision (the auto chain's included) the env also reads the progress
//! signature and counts the consecutive plays of the turn after which it was unchanged: a play is
//! a PLAY or USE_POTION applied at a COMBAT_TURN decision (by the agent or an AutoPolicy; a play's
//! HAND_SELECT, GRID_SELECT or CARD_CHOICE steps are not plays, and the signature is compared at
//! the next COMBAT_TURN decision, after them). Any change of the signature resets the count to 0,
//! and so does a new turn (or combat). When the count reaches `turn_stall_plays` the combat ends
//! there exactly as the stall rule ends it (outcome `STALLED`, the HP columns of a death). The
//! policy does not see this count (no observation column).
//!
//! **The play cap after a spent Invincible** (`EnvConfig::invincible_turn_plays`, 0 = off; the
//! user's rule of 2026-12-17). Once the Corrupt Heart's Invincible is spent no damage can land
//! on it before its next turn, and block does not carry: a deck that cycles for ever (the
//! Silent's discard engines) then plays on for a hundred plays that change nothing, and nothing
//! in the reward tells playing from ending the turn. So at every COMBAT_TURN decision (the auto
//! chain's included) of a turn in which the cap has not started, the env reads
//! [`EnvGame::invincible_spent_covered`] (a living monster's Invincible at 0 and the player's
//! block at least the most damage the monsters' moves can display, as the player knows them);
//! from the first decision at which it holds, the turn's card plays are counted (a PLAY applied
//! at a COMBAT_TURN decision, by the agent or an AutoPolicy; a play's HAND_SELECT, GRID_SELECT
//! or CARD_CHOICE steps are not plays and stay legal; a USE_POTION is not counted), and once
//! `invincible_turn_plays` of them were applied END_TURN is the only legal action at the turn's
//! COMBAT_TURN decisions: every PLAY, USE_POTION and DISCARD_POTION is masked (the potions had
//! the whole turn and the counted plays before it; a lone END_TURN is a decision the
//! single-legal rule applies by itself, so the agent and a search line end the turn there with
//! no decision; the bridge holds the caps: "Held" below). The condition is not read again once the count runs (Beat of
//! Death eating the block does not reopen the turn); a new turn (or combat, or episode) starts
//! afresh. It is a mask and nothing else: no outcome, no event, no observation column (the mask
//! is the observation: a function of the public state and the public history of the turn's
//! plays). A pool copy carries the count.
//!
//! **The hard cap on a turn's cards** (`EnvConfig::turn_card_plays`, 0 = off; the user's rule of
//! 2026-12-17: a turn of hundreds of cards is no play anyone wants to watch, and the long turns
//! of a deck that cycles for ever cost the search and the batches whether or not they win). At a
//! COMBAT_TURN decision at which the game's own count of the cards played this turn
//! ([`EnvGame::cards_played_this_turn`], the observation's `scalars.cards_played_this_turn`: a
//! copy played by Double Tap or Burst is a card of it) is at least `turn_card_plays`, END_TURN
//! is the only legal action, in every fight: the same mask as the cap above, with the same
//! choices (a play's own selections stay legal; every potion verb is masked at the cap; the
//! single-legal rule then ends the turn). It keeps no state of its own: the count is the game's,
//! which the network reads, so the policy can see the cap come.
//!
//! **Held** (`EnvConfig::play_caps_hold`, off; the bridge's alone): both caps are read and counted
//! as above and leave the mask as the game gives it; [`EnvSlot::play_capped`] then says where one
//! binds. The env's own END_TURN at a cap is an auto step, which the bridge sends to the real game:
//! it would end the turn of a human who plays with the advisor. The bridge asks at the network's
//! decisions and plays the END_TURN itself, so the network's games are the masked env's.
//!
//! **Empty episodes.** An episode that ends (or hits a cap) inside the auto chain before its
//! first agent decision has no transition to report. It is counted in `empty_episodes` and the
//! env moves on to the next seed; a panic while starting an episode is counted in
//! `engine_errors` and `start_errors` (with a repro) and likewise skipped. Both consume their
//! seed, a queued evaluation seed included. After `max_start_attempts` consecutive failures the
//! env is `broken`: `reset`/`step` return an error until a `reset` succeeds.

use crate::buffers::{FinalPool, ObsRow, ObsRowRef, StepRow};
use crate::config::{AutoPolicy, EnvConfig};
use crate::game::{EnvGame, ProgressBest, Status};
use crate::layout::{ACTION_COUNT, Action, END_TURN, IS_POTION_VERB, LAYOUT, LAYOUT_VERSION, Verb};
use crate::prof::{Lap, Sec, StepClass};
use crate::schema::{
    DecisionKind, EVENTS, ErrorCode, Outcome, SCHEMA_VERSION, SCHEMA_VERSION_I32, es, ev, sc,
};
use crate::seed::{SplitMix, splitmix64, train_seed};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};

const AUTO_SALT: u64 = 0x6175_746f_5f72_6e67; // "auto_rng"

/// The detail words [`EnvSlot::world_sig`] adds after the game's: the auto-policy stream.
pub const WORLD_DETAIL_ENV: usize = 1;
/// Their names.
pub const WORLD_DETAIL_ENV_NAMES: [&str; WORLD_DETAIL_ENV] = ["env_auto_rng"];
/// Salt of the auto-policy stream a determinized slot gets (`EnvSlot::determinize`).
const DET_SALT: u64 = 0x6465_7465_726d_696e; // "determin"

pub struct EnvSlot<G: EnvGame> {
    pub game: G,
    game_cfg: G::Config,
    id: u64,
    master: u64,
    /// Legality of the current decision.
    mask: [u8; ACTION_COUNT],
    started: bool,
    // Seeding.
    seed: u64,
    train_k: u64,
    queue: VecDeque<u64>,
    episodes: u64,
    auto_rng: SplitMix,
    // Episode counters.
    decisions: u32,
    auto_steps: u32,
    illegal: u32,
    history: Vec<u16>,
    // The no-forward-progress rule: the combat turn whose signature was read last (0: none yet
    // this episode), that signature, a scratch for the next one, and the turns since it changed.
    stall_turn: u32,
    stall_sig: Vec<i32>,
    stall_next: Vec<i32>,
    stall_count: u32,
    // The new-best rule's bests so far in the current combat (`EnvConfig::stall_best`).
    stall_best: ProgressBest,
    // The within-turn guard: the combat turn of the last COMBAT_TURN decision read (0: none since
    // the last out-of-combat decision or episode start), that decision's signature, a scratch for
    // the next one, the plays applied since that read, and the consecutive plays of the turn that
    // left the signature unchanged.
    play_turn: u32,
    play_sig: Vec<i32>,
    play_next: Vec<i32>,
    play_pending: u32,
    play_count: u32,
    // The play cap after a spent Invincible: the combat turn in which its condition first held
    // (0: not in the current turn), and the card plays applied in that turn since.
    inv_turn: u32,
    inv_plays: u32,
    // Whether a play cap binds at the current decision (masked, or under `play_caps_hold` said alone).
    capped: bool,
    // Final pool bookkeeping: total writes (the 1-based generation of the last write) and
    // writes since the pool was last released by Python.
    final_writes: u32,
    pending_finals: u32,
    /// Panics caught in this env: in `step` (reported as `ENGINE_ERROR` rows) and while
    /// starting an episode (`start_errors`, no ring row).
    pub engine_errors: u64,
    /// The part of `engine_errors` raised while starting an episode.
    pub start_errors: u64,
    /// Episodes that ended or hit a cap before their first agent decision (skipped, §7.3).
    pub empty_episodes: u64,
    /// Seeds skipped because the game refuses them ([`EnvGame::seed_allowed`]).
    pub refused_seeds: u64,
    /// Episodes the within-turn guard ended (`STALLED` with the plays' count at
    /// `turn_stall_plays`): a diagnostic beside the outcome, which the turn-counting rule shares.
    pub play_stalls: u64,
    /// Why the env could not start an episode (`max_start_attempts` consecutive failures).
    /// `reset`/`step` fail while set; a successful `reset` clears it.
    pub broken: Option<String>,
}

/// Clears the ring-only part of a row: no done flags, no error, no final ref.
fn clear_ring_fields(row: &mut StepRow<'_>) {
    row.events.fill(0);
    row.ep_stats.fill(0);
    *row.terminated = 0;
    *row.truncated = 0;
    *row.outcome = 0;
    *row.error_code = 0;
    *row.final_ref = -1;
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_string()
    }
}

impl<G: EnvGame> EnvSlot<G> {
    pub fn new(id: u64, master: u64, game_cfg: &G::Config) -> Self {
        Self {
            game: G::new(game_cfg),
            game_cfg: game_cfg.clone(),
            id,
            master,
            mask: [0; ACTION_COUNT],
            started: false,
            seed: 0,
            train_k: 0,
            queue: VecDeque::new(),
            episodes: 0,
            auto_rng: SplitMix(0),
            decisions: 0,
            auto_steps: 0,
            illegal: 0,
            history: Vec::with_capacity(256),
            stall_turn: 0,
            stall_sig: Vec::with_capacity(32),
            stall_next: Vec::with_capacity(32),
            stall_count: 0,
            stall_best: ProgressBest::default(),
            play_turn: 0,
            play_sig: Vec::with_capacity(32),
            play_next: Vec::with_capacity(32),
            play_pending: 0,
            play_count: 0,
            inv_turn: 0,
            inv_plays: 0,
            capped: false,
            final_writes: 0,
            pending_finals: 0,
            engine_errors: 0,
            start_errors: 0,
            empty_episodes: 0,
            refused_seeds: 0,
            play_stalls: 0,
            broken: None,
        }
    }

    pub fn mask(&self) -> &[u8; ACTION_COUNT] {
        &self.mask
    }
    /// The seed of the episode the slot plays now (the one its next decision belongs to; the
    /// seed that started it, after any refused or empty seed was skipped): what `ep_stats`'
    /// `seed_lo`/`seed_hi` say at its end.
    pub fn seed(&self) -> u64 {
        self.seed
    }
    pub fn is_started(&self) -> bool {
        self.started
    }
    pub fn is_legal(&self, a: i32) -> bool {
        (0..ACTION_COUNT as i32).contains(&a) && self.mask[a as usize] != 0
    }
    /// Reads the game's mask again after the caller changed it in place (the golden test's
    /// bridge: [`StsGame::unmask`], a human's move an env convention masks).
    ///
    /// The game's mask alone, without the env's own play caps (a human's move past one is legal
    /// already where the caps are held); its step counts as any play.
    ///
    /// [`StsGame::unmask`]: crate::sts::StsGame::unmask
    pub fn reread_mask(&mut self) {
        self.game.legal_mask(&mut self.mask);
    }
    /// Seeds queued for the next episodes (consumed front first; the training stream resumes
    /// once it is empty).
    pub fn set_seed_queue(&mut self, seeds: &[u64]) {
        self.queue.clear();
        self.queue.extend(seeds.iter().copied());
    }
    pub fn seed_queue_len(&self) -> usize {
        self.queue.len()
    }
    pub fn release_final_pool(&mut self) {
        self.pending_finals = 0;
    }

    /// Copies `src`'s episode into this slot (the search pool's clone, `crate::search`): the
    /// game's episode state, the mask, the seed, the auto-policy stream, the counters the caps
    /// read, the no-forward-progress rule's and the within-turn guard's state; not the slot's own
    /// machinery (its id, the seed queue and training stream, the episode and error counters, the
    /// final-pool bookkeeping). Afterwards the two step identically. The applied-action history (a crash
    /// repro's, which a pool slot never writes) and the game's input log
    /// ([`EnvGame::copy_episode_from`]) are not copied: they start empty.
    pub fn copy_episode_from(&mut self, src: &EnvSlot<G>) {
        self.game.copy_episode_from(&src.game);
        self.mask = src.mask;
        self.started = src.started;
        self.seed = src.seed;
        self.auto_rng = src.auto_rng;
        self.decisions = src.decisions;
        self.auto_steps = src.auto_steps;
        self.illegal = src.illegal;
        self.history.clear();
        self.stall_turn = src.stall_turn;
        self.stall_sig.clone_from(&src.stall_sig);
        self.stall_count = src.stall_count;
        self.stall_best = src.stall_best;
        self.play_turn = src.play_turn;
        self.play_sig.clone_from(&src.play_sig);
        self.play_pending = src.play_pending;
        self.play_count = src.play_count;
        self.inv_turn = src.inv_turn;
        self.inv_plays = src.inv_plays;
        self.capped = src.capped;
        self.broken.clone_from(&src.broken);
    }

    /// The search's free-kill probe at this slot's decision ([`EnvGame::free_kill_probe`]; track
    /// FK-3b): zeros for a slot whose episode ended or broke. A panic gives zeros and marks the
    /// slot broken (`hand_dmg` may have left a card mid-computation), as [`Self::step_leaf`] does.
    pub fn free_kill_probe(&mut self, policy: i32, audit: bool, out: &mut [i32]) {
        out.fill(0);
        if self.broken.is_some() || !self.started {
            return;
        }
        let game = &mut self.game;
        if catch_unwind(AssertUnwindSafe(|| {
            game.free_kill_probe(policy, audit, out)
        }))
        .is_err()
        {
            out.fill(0);
            self.broken = Some("the free-kill probe panicked".into());
        }
    }

    /// Resamples the game's hidden state from `seed` ([`EnvGame::determinize`]; the search
    /// pool's roots), and the env's own auto-policy stream with it (an `AutoPolicy::Random`
    /// choice is hidden too). Nothing public moves, so the mask stays.
    pub fn determinize(&mut self, seed: u64) -> Result<(), String> {
        self.game.determinize(seed)?;
        self.auto_rng = SplitMix(splitmix64(seed ^ AUTO_SALT ^ DET_SALT));
        Ok(())
    }

    /// The slot's world-dependence signature ([`EnvGame::world_sig`]; the search pool's
    /// `pool_world_sig`): the game's, with the env's own resampled state mixed into the digest,
    /// the auto-policy stream ([`Self::determinize`] reseeds it; an `AutoPolicy::Random` draw
    /// advances it). `out`: 2 words, or with `detail` the game's detail words and then the
    /// auto-policy stream's state as the last ([`WORLD_DETAIL_ENV`] more than the game's).
    /// `false` for a game with no such notion.
    pub fn world_sig(&self, detail: bool, out: &mut [u64]) -> bool {
        let auto = splitmix64(self.auto_rng.0 ^ AUTO_SALT);
        if detail {
            let n = out.len() - WORLD_DETAIL_ENV;
            if !self.game.world_sig(true, &mut out[..n]) {
                return false;
            }
            out[n] = auto;
        } else {
            if !self.game.world_sig(false, out) {
                return false;
            }
            out[0] = splitmix64(out[0] ^ auto);
        }
        true
    }

    /// Whether nothing can be played from the slot as from its other worlds (the search pool's
    /// `pool_stopped`): the slot is broken (a root the determinizer refused, a panic), or its
    /// game is stopped ([`EnvGame::stopped`]: every step an engine error).
    pub fn stopped(&self) -> bool {
        self.broken.is_some() || self.game.stopped()
    }

    /// The search pool's step: steps 1–4 without the autoreset and, when the episode ended, the
    /// final observation into the row (after a true end, the stall rule's included, an all-zero
    /// mask, where a `final_obs_all_done` final-pool row of a stalled end would keep the live
    /// mask; after a cut the decision the cap stopped at, its mask included) and the slot marked
    /// not started, so no later expansion starts from it. A panic becomes an `ENGINE_ERROR` row
    /// (a zeroed observation, no repro) and marks the slot broken.
    pub fn step_leaf(&mut self, a: i32, row: &mut StepRow<'_>, cfg: &EnvConfig) {
        let res = catch_unwind(AssertUnwindSafe(|| self.step_episode(a, row, None, cfg)));
        self.leaf_end(res, row, cfg);
    }

    /// [`Self::step_leaf`] for a line that plays by rule where it has no choice (the search
    /// pool's `pool_step_chain`; the deep labeller's lines): the step `a`, then, while the
    /// episode goes on, the decision's mask holds exactly one legal action, its kind is none of
    /// `stop_kinds` (bit `k` set: `DecisionKind` `k` stops the chain) and fewer than `budget`
    /// further steps were taken, that one action as a further step. Returns the further steps
    /// taken (0: the plain `step_leaf`).
    ///
    /// The slot and the row end as `1 + n` calls of `step_leaf` with the same actions leave
    /// them, byte for byte: every step is the env's own (`step_episode`'s apply, auto chain,
    /// stall rule and caps, the ring fields cleared per step, so the row's `events` are the last
    /// step's), and the row's observation is written once, after the last step (the encode reads
    /// the state alone; a step never reads the row). A panic at any step is that step's
    /// `ENGINE_ERROR` row; the count is then the further steps begun, the panicking one included
    /// when it is a further step (the count goes up before the step is applied).
    pub fn step_leaf_chain(
        &mut self,
        a: i32,
        row: &mut StepRow<'_>,
        cfg: &EnvConfig,
        stop_kinds: u32,
        budget: u32,
    ) -> u32 {
        let mut extra = 0u32;
        let res = catch_unwind(AssertUnwindSafe(|| {
            let mut a = a;
            loop {
                clear_ring_fields(row);
                if !self.is_legal(a) {
                    // (`step_episode`'s refusal; only the first action can be illegal)
                    *row.error_code = ErrorCode::IllegalAction as u8;
                    row.events[ev::ILLEGAL] = 1;
                    self.illegal += 1;
                    self.encode(&mut row.obs, cfg);
                    return false;
                }
                self.decisions += 1;
                let st = self.apply_counted(a as u16, row.events, cfg);
                let status = self.settle(st, row.events, cfg);
                if !status.is_done()
                    && extra < budget
                    && let Some(next) = self.sole_action(stop_kinds)
                {
                    extra += 1;
                    a = next as i32;
                    continue;
                }
                return self.finish_step(status, row, None, cfg);
            }
        }));
        self.leaf_end(res, row, cfg);
        extra
    }

    /// The decision's one legal action, when its mask holds exactly one and its kind is none of
    /// `stop_kinds` ([`Self::step_leaf_chain`]).
    fn sole_action(&self, stop_kinds: u32) -> Option<u16> {
        let kind = self.game.decision_kind();
        if kind == DecisionKind::Terminal || (stop_kinds >> (kind as u32)) & 1 != 0 {
            return None;
        }
        let mut only = None;
        for (w, bytes) in self.mask.as_chunks::<8>().0.iter().enumerate() {
            if u64::from_ne_bytes(*bytes) == 0 {
                continue;
            }
            for (j, &b) in bytes.iter().enumerate() {
                if b != 0 {
                    if only.is_some() {
                        return None;
                    }
                    only = Some((w * 8 + j) as u16);
                }
            }
        }
        only
    }

    /// The end of a pool step ([`Self::step_leaf`]'s docs): the final observation of an ended
    /// episode, or the `ENGINE_ERROR` row of a panic.
    fn leaf_end(
        &mut self,
        res: Result<bool, Box<dyn std::any::Any + Send>>,
        row: &mut StepRow<'_>,
        cfg: &EnvConfig,
    ) {
        match res {
            Ok(false) => {}
            Ok(true) => {
                // A true end has no legal action, the env's own ends (the stall rule)
                // included: the game's phase may still be a decision there.
                let ended = *row.terminated != 0;
                self.encode_masked(&mut row.obs, cfg, ended);
                self.started = false;
            }
            Err(payload) => {
                let msg = panic_message(&*payload);
                self.engine_errors += 1;
                clear_ring_fields(row);
                row.obs.zero();
                crate::derive::write(&mut row.obs); // the derived tables of the zeroed row
                *row.error_code = ErrorCode::EngineError as u8;
                *row.truncated = 1;
                *row.outcome = Outcome::EngineError as u8;
                self.write_ep_stats(row, Outcome::EngineError, false);
                self.broken = Some(msg);
            }
        }
    }

    /// The current decision's legality: the game's mask, then the env's own rule on it (the
    /// play cap after a spent Invincible, the hard cap on a turn's cards).
    fn refresh_mask(&mut self, cfg: &EnvConfig) {
        self.game.legal_mask(&mut self.mask);
        self.cap_plays(cfg);
    }

    /// The env's two play caps at the current decision (module docs: the play cap after a spent
    /// Invincible, the hard cap on a turn's cards), on the game's mask in `self.mask`: at a
    /// COMBAT_TURN decision at which either binds, END_TURN alone is left legal.
    fn cap_plays(&mut self, cfg: &EnvConfig) {
        self.capped = false;
        if cfg.invincible_turn_plays == 0 && cfg.turn_card_plays == 0 {
            return;
        }
        let invincible = self.cap_invincible(cfg);
        let hard = cfg.turn_card_plays > 0
            && self.game.decision_kind() == DecisionKind::CombatTurn
            && self.game.cards_played_this_turn() >= cfg.turn_card_plays;
        self.capped = (invincible || hard) && self.mask[END_TURN as usize] != 0;
        if self.capped && !cfg.play_caps_hold {
            self.mask.fill(0);
            self.mask[END_TURN as usize] = 1;
        }
    }

    /// Whether one of the two play caps binds at the current decision (module docs): END_TURN is
    /// then the only legal action, or under `EnvConfig::play_caps_hold` the one the caps ask for.
    pub fn play_capped(&self) -> bool {
        self.capped
    }

    /// The play cap after a spent Invincible at the current decision (module docs): at a
    /// COMBAT_TURN decision starts the turn's count where the condition first holds; whether
    /// the count is at the cap there.
    fn cap_invincible(&mut self, cfg: &EnvConfig) -> bool {
        if cfg.invincible_turn_plays == 0 {
            return false;
        }
        let turn = self.game.combat_turn();
        if turn == 0 {
            // Outside combat: the next combat starts afresh.
            self.inv_turn = 0;
            self.inv_plays = 0;
            return false;
        }
        if self.game.decision_kind() != DecisionKind::CombatTurn {
            // A play's own selections (and an ended episode): nothing is read or masked.
            return false;
        }
        if self.inv_turn != turn {
            // Not started in this turn: the condition is read (never again once it held).
            self.inv_plays = 0;
            if !self.game.invincible_spent_covered() {
                self.inv_turn = 0;
                return false;
            }
            self.inv_turn = turn;
        }
        self.inv_plays >= cfg.invincible_turn_plays
    }

    /// The next seed the game plays: queued seeds first, then the training stream. Seeds the
    /// game refuses ([`EnvGame::seed_allowed`]) are consumed and skipped.
    fn next_seed(&mut self) -> u64 {
        loop {
            let s = match self.queue.pop_front() {
                Some(s) => s,
                None => {
                    let s = train_seed(self.master, self.id, self.train_k);
                    self.train_k += 1;
                    s
                }
            };
            if G::seed_allowed(s) {
                return s;
            }
            self.refused_seeds += 1;
        }
    }

    /// Starts the next episode that reaches an agent decision and writes its first observation
    /// into `obs`. Episodes that end or panic before that decision are counted and skipped (see
    /// the module docs); after `max_start_attempts` of them in a row this gives up.
    pub fn start_episode(&mut self, obs: &mut ObsRow<'_>, cfg: &EnvConfig) -> Result<(), String> {
        self.started = false;
        for _ in 0..cfg.max_start_attempts {
            self.seed = self.next_seed();
            self.episodes += 1;
            self.decisions = 0;
            self.auto_steps = 0;
            self.illegal = 0;
            self.history.clear();
            self.stall_turn = 0;
            self.stall_count = 0;
            self.play_turn = 0;
            self.play_pending = 0;
            self.play_count = 0;
            self.inv_turn = 0;
            self.inv_plays = 0;
            self.auto_rng = SplitMix(splitmix64(self.seed ^ AUTO_SALT));
            match catch_unwind(AssertUnwindSafe(|| self.begin(obs, cfg))) {
                Ok(Status::Ongoing) => {
                    self.started = true;
                    return Ok(());
                }
                Ok(_) => self.empty_episodes += 1,
                Err(payload) => {
                    self.engine_errors += 1;
                    self.start_errors += 1;
                    if let Some(dir) = &cfg.crash_dir {
                        self.write_repro(dir, "start", &panic_message(&*payload), cfg);
                    }
                }
            }
        }
        Err(format!(
            "{} consecutive episodes ended or panicked before their first agent decision \
             (last seed {:#x}); check the auto config, the caps and the crash repros",
            cfg.max_start_attempts, self.seed
        ))
    }

    /// Resets the game to `self.seed` and settles it; encodes the observation if an agent
    /// decision was reached.
    fn begin(&mut self, obs: &mut ObsRow<'_>, cfg: &EnvConfig) -> Status {
        let mut lap = Lap::start();
        self.game.reset(self.seed);
        if self.game.decision_kind() == DecisionKind::Terminal {
            // Ended while settling to its first decision (e.g. an UNIMPLEMENTED stop): an empty
            // episode, like one that ends in the auto chain.
            return Status::Terminated(Outcome::None);
        }
        self.refresh_mask(cfg);
        lap.mark(Sec::Start);
        let mut scratch = [0i32; EVENTS];
        let status = self.settle(Status::Ongoing, &mut scratch, cfg);
        if !status.is_done() {
            self.encode(obs, cfg);
        }
        status
    }

    fn apply_counted(&mut self, a: u16, events: &mut [i32], cfg: &EnvConfig) -> Status {
        let act = Action::decode(a).expect("validated action");
        if cfg.turn_stall_plays > 0
            && matches!(LAYOUT[a as usize].verb, Verb::Play | Verb::UsePotion)
            && self.game.decision_kind() == DecisionKind::CombatTurn
        {
            self.play_pending += 1;
        }
        if cfg.invincible_turn_plays > 0
            && self.inv_turn != 0
            && LAYOUT[a as usize].verb == Verb::Play
            && self.game.decision_kind() == DecisionKind::CombatTurn
            && self.inv_turn == self.game.combat_turn()
        {
            self.inv_plays += 1;
        }
        self.history.push(a);
        let st = self.game.apply(act, events);
        self.refresh_mask(cfg);
        st
    }

    /// The action the auto chain takes at the current decision, if any.
    fn auto_action(&mut self, cfg: &EnvConfig) -> Option<u16> {
        let kind = self.game.decision_kind();
        if kind == DecisionKind::Terminal {
            return None;
        }
        // The game's own conventions first (DESIGN §6: a gold reward is claimed by itself).
        if let Some(a) = self.game.forced_action() {
            let a = a.index();
            assert!(
                self.mask[a as usize] != 0,
                "the game's forced action {a} is not legal at {kind:?}"
            );
            return Some(a);
        }
        // The single-legal test (§7.3): at COMBAT_TURN it counts the full mask; elsewhere it
        // ignores potion verbs, except DISCARD_POTION while an item is blocked only by full
        // potion slots. The game may keep the decision for the agent even so
        // (`EnvGame::single_legal_auto` false: the real game's afterstate nodes out of combat).
        let ignore_potions = kind != DecisionKind::CombatTurn;
        let discard_counts = ignore_potions && self.game.discard_potion_counts();
        let counts = |a: usize| {
            !ignore_potions
                || !IS_POTION_VERB[a]
                || (discard_counts && LAYOUT[a].verb == Verb::DiscardPotion)
        };
        let mut n_legal = 0u32;
        let mut n_counted = 0u32;
        let mut first_counted = None;
        let mut first_legal = None;
        // The legal actions in index order, eight mask bytes at a time (a decision has a few legal
        // actions among the 256: the zero words are skipped whole).
        const _: () = assert!(ACTION_COUNT.is_multiple_of(8), "the mask in whole words");
        for (w, bytes) in self.mask.as_chunks::<8>().0.iter().enumerate() {
            if u64::from_ne_bytes(*bytes) == 0 {
                continue;
            }
            for (j, &b) in bytes.iter().enumerate() {
                let a = w * 8 + j;
                if b != 0 {
                    n_legal += 1;
                    first_legal.get_or_insert(a as u16);
                    if counts(a) {
                        n_counted += 1;
                        first_counted.get_or_insert(a as u16);
                    }
                }
            }
        }
        assert!(n_legal > 0, "no legal action at decision kind {kind:?}");
        match cfg.auto[kind as usize] {
            AutoPolicy::Agent => {
                if cfg.single_legal_auto && n_counted == 1 && self.game.single_legal_auto() {
                    first_counted
                } else {
                    None
                }
            }
            AutoPolicy::FirstLegal => first_counted.or(first_legal),
            AutoPolicy::Random => {
                // Uniform over the counted actions (over all legal ones if none count).
                let (pool, use_counted) = if n_counted > 0 {
                    (n_counted, true)
                } else {
                    (n_legal, false)
                };
                let mut k = self.auto_rng.below(pool as u64) as u32;
                for a in 0..ACTION_COUNT {
                    if self.mask[a] != 0 && (!use_counted || counts(a)) {
                        if k == 0 {
                            return Some(a as u16);
                        }
                        k -= 1;
                    }
                }
                unreachable!()
            }
        }
    }

    /// The no-forward-progress rule at the current decision (module docs): at the first decision
    /// of a player turn, reads the progress signature and advances or resets the count.
    fn track_progress(&mut self, cfg: &EnvConfig) {
        if cfg.stall_turns == 0 {
            return;
        }
        let turn = self.game.combat_turn();
        if turn == 0 {
            // Outside combat (`combat_turn`'s contract): the next combat starts afresh, even one
            // whose first turn number equals the last one read (M3's runs play several combats).
            self.stall_turn = 0;
            self.stall_count = 0;
            return;
        }
        if turn == self.stall_turn {
            return;
        }
        if !self.game.progress_signature(&mut self.stall_next) {
            return;
        }
        // A later turn of the same combat compares; turn 1 or a lower turn (a new combat)
        // starts afresh.
        let same_combat = self.stall_turn != 0 && turn > self.stall_turn;
        let progress = if cfg.stall_best {
            self.game.progress_best(
                &self.stall_sig,
                &self.stall_next,
                &mut self.stall_best,
                !same_combat,
            )
        } else {
            self.stall_next != self.stall_sig
        };
        self.stall_count = if same_combat && !progress {
            self.stall_count + (turn - self.stall_turn)
        } else {
            0
        };
        self.stall_turn = turn;
        std::mem::swap(&mut self.stall_sig, &mut self.stall_next);
    }

    /// The within-turn guard at the current decision (module docs): at a COMBAT_TURN decision,
    /// reads the progress signature and advances the turn's count of unchanged plays by the plays
    /// applied since the last read, or resets it (a new turn or combat, or a changed signature).
    fn track_plays(&mut self, cfg: &EnvConfig) {
        if cfg.turn_stall_plays == 0 {
            return;
        }
        let turn = self.game.combat_turn();
        if turn == 0 {
            // Outside combat: the next combat starts afresh.
            self.play_turn = 0;
            self.play_pending = 0;
            self.play_count = 0;
            return;
        }
        if self.game.decision_kind() != DecisionKind::CombatTurn
            || !self.game.progress_signature(&mut self.play_next)
        {
            return;
        }
        self.play_count = if turn == self.play_turn && self.play_next == self.play_sig {
            self.play_count + self.play_pending
        } else {
            0
        };
        self.play_pending = 0;
        self.play_turn = turn;
        std::mem::swap(&mut self.play_sig, &mut self.play_next);
    }

    /// The env's own ends at the current decision: the no-forward-progress rule and the
    /// within-turn guard, then the caps.
    fn cap_status(&self, cfg: &EnvConfig) -> Status {
        if (cfg.stall_turns > 0 && self.stall_count >= cfg.stall_turns)
            || (cfg.turn_stall_plays > 0 && self.play_count >= cfg.turn_stall_plays)
        {
            Status::Terminated(Outcome::Stalled)
        } else if cfg.revive_turn_cap > 0
            && self.game.combat_turn() > cfg.revive_turn_cap.min(cfg.turn_cap)
            && self.game.revive_fight()
        {
            // The revive fights' own cap, or the turn cap when that is lower: always a loss
            // (module docs; the Ironclad's run turn cap, 30 since 2026-10-12, sits below the
            // trainer's revive cap, 50; a class whose run turn cap is above it, the Silent's
            // since 2026-12-15, `sts::run_turn_cap`, ends these fights at the revive cap).
            Status::Terminated(Outcome::TurnCap)
        } else if self.decisions + self.auto_steps >= cfg.decision_cap {
            Self::cap_end(Outcome::DecisionCap, cfg.caps_lose)
        } else if self.game.combat_turn() > cfg.turn_cap {
            Self::cap_end(Outcome::TurnCap, cfg.caps_lose)
        } else {
            Status::Ongoing
        }
    }

    /// A cap's end: a truncation, or a loss when caps cost a death (`EnvConfig::caps_lose`).
    fn cap_end(outcome: Outcome, lose: bool) -> Status {
        if lose {
            Status::Terminated(outcome)
        } else {
            Status::Truncated(outcome)
        }
    }

    /// Runs the auto chain from `status` until an agent decision or the end of the episode.
    fn settle(&mut self, mut status: Status, events: &mut [i32], cfg: &EnvConfig) -> Status {
        let mut chain = 0u32;
        let mut lap = Lap::start();
        loop {
            if status.is_done() {
                return status;
            }
            self.track_progress(cfg);
            self.track_plays(cfg);
            let cap = self.cap_status(cfg);
            if cap.is_done() {
                lap.mark(Sec::Chain);
                return cap;
            }
            let Some(a) = self.auto_action(cfg) else {
                lap.mark(Sec::Chain);
                return status;
            };
            chain += 1;
            assert!(
                chain <= cfg.max_auto_chain,
                "auto chain exceeded {} steps",
                cfg.max_auto_chain
            );
            self.auto_steps += 1;
            events[ev::AUTO_STEPS] += 1;
            lap.mark(Sec::Chain);
            status = self.apply_counted(a, events, cfg);
            lap.mark(Sec::ApplyAuto);
        }
    }

    /// Writes the observation of the current state (tables, then mask and hand_dmg, then the
    /// derived tables `counts` and `hashes` of the row as written: [`crate::derive`]).
    pub fn encode(&mut self, obs: &mut ObsRow<'_>, cfg: &EnvConfig) {
        self.encode_masked(obs, cfg, false);
    }

    /// [`Self::encode`], with the mask all zero instead of the game's when `no_legal` (a true
    /// end's final row, [`Self::step_leaf`]): the derived tables are of the row as written.
    fn encode_masked(&mut self, obs: &mut ObsRow<'_>, cfg: &EnvConfig, no_legal: bool) {
        let mut whole = Lap::start();
        self.game.encode(obs);
        let kind = self.game.decision_kind();
        obs.scalars[sc::DECISION_KIND] = kind as i32;
        obs.scalars[sc::SCHEMA_VERSION] = SCHEMA_VERSION_I32;
        obs.scalars[sc::NO_PROGRESS_TURNS] = if cfg.stall_turns > 0 {
            self.stall_count as i32
        } else {
            0
        };
        if no_legal {
            obs.mask.fill(0);
        } else {
            obs.mask.copy_from_slice(&self.mask);
        }
        let mut lap = Lap::start();
        if cfg.hand_dmg && kind == DecisionKind::CombatTurn {
            self.game.hand_dmg(obs.hand_dmg);
        } else {
            obs.hand_dmg.fill(-1);
        }
        lap.mark(Sec::HandDmg);
        crate::derive::write(obs);
        whole.mark(Sec::Encode);
    }

    /// Re-reads the current decision after the caller changed the game in place (the golden
    /// test's bridge: a card's cost, `EnvEpisode.set_card_cost` through [`StsGame::game_mut`],
    /// which marks the legal inputs stale): the mask, then the observation into `obs`
    /// ([`Self::encode`]). The decision itself and the counters are unchanged; the play
    /// caps' condition is read again.
    ///
    /// [`StsGame::game_mut`]: crate::sts::StsGame::game_mut
    pub fn refresh_decision(&mut self, obs: &mut ObsRow<'_>, cfg: &EnvConfig) {
        self.refresh_mask(cfg);
        self.encode(obs, cfg);
    }

    /// The game was replaced in place by a loaded state (the golden test's bridge:
    /// `StsGame::adopt`): the episode's counters, its action history, the auto-policy stream, the
    /// no-progress rule and the within-turn guard start afresh, as at an episode's start. An
    /// adopted episode is then what its three texts say and nothing else: a new slot that loads
    /// them (a worker's mirror, a rebuilt env) counts and draws as this one does. The caller then
    /// settles the decision ([`Self::settle_decision`]).
    pub fn reset_guards(&mut self) {
        self.decisions = 0;
        self.auto_steps = 0;
        self.illegal = 0;
        self.history.clear();
        self.stall_turn = 0;
        self.stall_count = 0;
        self.play_turn = 0;
        self.play_pending = 0;
        self.play_count = 0;
        self.inv_turn = 0;
        self.inv_plays = 0;
        self.auto_rng = SplitMix(splitmix64(self.seed ^ AUTO_SALT));
    }

    /// [`Self::refresh_decision`], then the env's auto chain at the re-read decision, as a step's
    /// end runs it (the game's forced actions, the single-legal auto-applies, the caps): a state
    /// edit can make the rule act where it did not (a potion removed at a reward screen makes its
    /// potion item claimable, which `auto_claim_potions` claims). Each auto step counts as one
    /// (`auto_steps`) and its events go to `row`'s. The row is written as a step writes it
    /// ([`Self::step_no_reset`]: the settled decision's observation, or at an end the done flags,
    /// the outcome and `ep_stats`; no final pool); `Ok(true)` when the chain ended the episode. A
    /// panic is caught and returned as its message (the game is then half-updated: the caller's
    /// episode is over).
    pub fn settle_decision(
        &mut self,
        row: &mut StepRow<'_>,
        cfg: &EnvConfig,
    ) -> Result<bool, String> {
        catch_unwind(AssertUnwindSafe(|| {
            clear_ring_fields(row);
            self.refresh_mask(cfg);
            let status = self.settle(Status::Ongoing, row.events, cfg);
            self.finish_step(status, row, None, cfg)
        }))
        .map_err(|p| panic_message(&*p))
    }

    /// Resets to a new episode and writes its first observation with clean ring fields.
    /// Sets or clears `broken`.
    pub fn reset_into(&mut self, row: &mut StepRow<'_>, cfg: &EnvConfig) {
        clear_ring_fields(row);
        self.pending_finals = 0;
        self.broken = self.start_episode(&mut row.obs, cfg).err();
    }

    fn write_ep_stats(&self, row: &mut StepRow<'_>, outcome: Outcome, with_game: bool) {
        let s = &mut *row.ep_stats;
        if with_game {
            let g = self.game.stats();
            s[es::FLOOR] = g.floor;
            s[es::ACT] = g.act;
            s[es::TURNS] = g.turns;
            s[es::PASSES] = g.passes;
            s[es::DECK_SIZE] = g.deck_size;
            s[es::RELICS] = g.relics;
            s[es::HP] = g.hp;
            s[es::MAX_HP] = g.max_hp;
            s[es::CONTENT_MASK_ID] = g.content_mask_id;
            s[es::ENCOUNTER_ID] = g.encounter_id;
            s[es::START_HP] = g.start_hp;
            s[es::START_MAX_HP] = g.start_max_hp;
            s[es::SAMPLER_ID] = g.sampler_id;
            s[es::ASCENSION] = g.ascension;
            s[es::SCENARIO] = g.scenario;
            s[es::EXAM_ENCOUNTER_ID] = g.exam_encounter_id;
            s[es::EXAM_HP] = g.exam_hp;
            s[es::EXAM_MAX_HP] = g.exam_max_hp;
            s[es::START_ACT] = g.start_act;
            s[es::START_FLOOR] = g.start_floor;
            s[es::LAST_ENCOUNTER_ID] = g.last_encounter_id;
            s[es::HEART_KILLED] = g.heart_killed;
            s[es::FORFEIT_KEYS] = g.forfeit_keys;
        }
        s[es::WIN] = matches!(
            outcome,
            Outcome::Victory | Outcome::CombatWon | Outcome::StopAt | Outcome::ActEnd
        ) as i32;
        s[es::DECISIONS] = self.decisions as i32;
        s[es::AUTO_STEPS] = self.auto_steps as i32;
        s[es::SEED_LO] = self.seed as u32 as i32;
        s[es::SEED_HI] = (self.seed >> 32) as u32 as i32;
        s[es::OUTCOME] = outcome as i32;
        s[es::ILLEGAL] = self.illegal as i32;
    }

    /// Claims the env's next final-pool slot: returns (slot, generation) and flags overflow.
    fn claim_final(&mut self, kf: usize, row: &mut StepRow<'_>) -> (usize, u32) {
        let k = self.final_writes as usize % kf;
        if self.pending_finals as usize >= kf {
            row.events[ev::FINAL_OVERFLOW] = 1;
        }
        self.final_writes += 1;
        self.pending_finals += 1;
        (k, self.final_writes)
    }

    /// One agent step (steps 1–5 of the module docs) with panic isolation. `prev` is the
    /// observation the agent acted on (the ENGINE_ERROR final row), if the caller has it.
    pub fn step(
        &mut self,
        a: i32,
        row: &mut StepRow<'_>,
        prev: Option<ObsRowRef<'_>>,
        mut fin: Option<&mut FinalPool<'_>>,
        cfg: &EnvConfig,
    ) {
        let lap = Lap::start();
        let class = self.step_class(a);
        let r = catch_unwind(AssertUnwindSafe(|| {
            self.step_episode(a, row, fin.as_deref_mut(), cfg)
        }));
        let ended = match r {
            Ok(ended) => ended,
            Err(payload) => {
                self.on_panic(&*payload, row, prev, fin, cfg);
                true
            }
        };
        if ended {
            // Same-step autoreset. Its own failures never touch the finished episode's row.
            self.broken = self.start_episode(&mut row.obs, cfg).err();
        }
        lap.step_done(if ended { StepClass::Reset } else { class });
    }

    /// The profile's class of a step with action `a` at the current decision ([`crate::prof`]).
    fn step_class(&self, a: i32) -> StepClass {
        if !crate::prof::ENABLED {
            return StepClass::Other;
        }
        match self.game.decision_kind() {
            DecisionKind::CombatTurn => {
                let end = (0..ACTION_COUNT as i32).contains(&a)
                    && LAYOUT[a as usize].verb == Verb::EndTurn;
                if end {
                    StepClass::EndTurn
                } else {
                    StepClass::Play
                }
            }
            DecisionKind::HandSelect | DecisionKind::GridSelect | DecisionKind::CardChoice => {
                StepClass::Select
            }
            DecisionKind::Map => StepClass::Map,
            _ => StepClass::Other,
        }
    }

    /// One agent step **without** the same-step autoreset (episode export): steps 1–4 for the
    /// agent's episode with no final pool. `Ok(true)` if the episode ended; the game then still
    /// holds its end state, and the caller decides what comes next. A panic is returned as the
    /// error (no ENGINE_ERROR row, no repro).
    pub fn step_no_reset(
        &mut self,
        a: i32,
        row: &mut StepRow<'_>,
        cfg: &EnvConfig,
    ) -> Result<bool, String> {
        catch_unwind(AssertUnwindSafe(|| self.step_episode(a, row, None, cfg)))
            .map_err(|p| panic_message(&*p))
    }

    /// Steps 1–4 for the agent's episode; true if it ended (the caller starts the next one).
    /// Panics propagate to [`EnvSlot::step`].
    fn step_episode(
        &mut self,
        a: i32,
        row: &mut StepRow<'_>,
        fin: Option<&mut FinalPool<'_>>,
        cfg: &EnvConfig,
    ) -> bool {
        clear_ring_fields(row);
        if !self.is_legal(a) {
            *row.error_code = ErrorCode::IllegalAction as u8;
            row.events[ev::ILLEGAL] = 1;
            self.illegal += 1;
            self.encode(&mut row.obs, cfg);
            return false;
        }
        self.decisions += 1;
        let mut lap = Lap::start();
        let st = self.apply_counted(a as u16, row.events, cfg);
        lap.mark(Sec::ApplyAgent);
        let status = self.settle(st, row.events, cfg);
        self.finish_step(status, row, fin, cfg)
    }

    /// The end of a step whose chain settled to `status` ([`Self::step_episode`],
    /// [`Self::settle_decision`]): an ongoing episode's observation into the row (`false`), or
    /// the end's done flags, outcome and `ep_stats` (the stall rule's and the caps' losses read as
    /// deaths), and the final pool's row where one is kept (`true`).
    fn finish_step(
        &mut self,
        status: Status,
        row: &mut StepRow<'_>,
        fin: Option<&mut FinalPool<'_>>,
        cfg: &EnvConfig,
    ) -> bool {
        let (terminated, outcome) = match status {
            Status::Ongoing => {
                self.encode(&mut row.obs, cfg);
                return false;
            }
            Status::Terminated(o) => (true, o),
            Status::Truncated(o) => (false, o),
        };
        *row.terminated = terminated as u8;
        *row.truncated = !terminated as u8;
        *row.outcome = outcome as u8;
        self.write_ep_stats(row, outcome, true);
        if outcome == Outcome::Stalled {
            if cfg.turn_stall_plays > 0 && self.play_count >= cfg.turn_stall_plays {
                self.play_stalls += 1;
            }
            row.events[ev::STALLED] = 1;
        }
        let lost_by_rule = outcome == Outcome::Stalled
            || (terminated && matches!(outcome, Outcome::TurnCap | Outcome::DecisionCap));
        if lost_by_rule {
            // A loss by rule reads as a death in the HP columns (module docs).
            row.events[ev::HP_LOST] += row.ep_stats[es::HP].max(0);
            row.ep_stats[es::HP] = 0;
        }
        if (!terminated || cfg.final_obs_all_done)
            && let Some(fin) = fin
        {
            let (k, generation) = self.claim_final(fin.kf, row);
            // Invalid until the row is complete, in case the encoder panics halfway.
            fin.gen_[k] = 0;
            let mut frow = fin.obs.row(k);
            self.encode(&mut frow, cfg);
            fin.gen_[k] = generation as i32;
            *row.final_ref = k as i16;
            row.ep_stats[es::FINAL_GEN] = generation as i32;
        }
        true
    }

    /// The ENGINE_ERROR path after a panic in the agent's episode: truncate, final row = the
    /// last good observation (`prev`), write a repro. The caller then starts the next episode.
    fn on_panic(
        &mut self,
        payload: &(dyn std::any::Any + Send),
        row: &mut StepRow<'_>,
        prev: Option<ObsRowRef<'_>>,
        fin: Option<&mut FinalPool<'_>>,
        cfg: &EnvConfig,
    ) {
        self.engine_errors += 1;
        let msg = panic_message(payload);
        clear_ring_fields(row);
        *row.error_code = ErrorCode::EngineError as u8;
        *row.truncated = 1;
        *row.outcome = Outcome::EngineError as u8;
        self.write_ep_stats(row, Outcome::EngineError, false);
        if let (Some(fin), Some(prev)) = (fin, prev) {
            let (k, generation) = self.claim_final(fin.kf, row);
            fin.obs.row(k).copy_from(&prev);
            fin.gen_[k] = generation as i32;
            *row.final_ref = k as i16;
            row.ep_stats[es::FINAL_GEN] = generation as i32;
        }
        if let Some(dir) = &cfg.crash_dir {
            self.write_repro(dir, "step", &msg, cfg);
        }
    }

    /// A crash repro (§8): enough to replay the episode (seed, configs, every applied action
    /// including auto-steps). `phase` is "step" (an ENGINE_ERROR row) or "start".
    fn write_repro(&self, dir: &std::path::Path, phase: &str, msg: &str, cfg: &EnvConfig) {
        let mut body = serde_json::json!({
            "game": G::NAME,
            "phase": phase,
            "env": self.id,
            "master_seed": self.master,
            "seed": self.seed,
            "episode": self.episodes,
            "message": msg,
            "history": self.history,
            "env_config": format!("{cfg:?}"),
            "game_config": format!("{:?}", self.game_cfg),
            "schema_version": [SCHEMA_VERSION.0, SCHEMA_VERSION.1],
            "layout_version": LAYOUT_VERSION,
            "sts_env_version": env!("CARGO_PKG_VERSION"),
        });
        // The game's own replay data (the real game: spec, content, inputs). A game that
        // panicked may be half-updated, so its hook is isolated too.
        let extra = catch_unwind(AssertUnwindSafe(|| self.game.repro_extra()));
        match extra {
            Ok(Some(serde_json::Value::Object(m))) => {
                for (k, v) in m {
                    body[k] = v;
                }
            }
            Ok(_) => {}
            Err(p) => body["repro_extra_error"] = serde_json::json!(panic_message(&*p)),
        }
        let path = dir.join(format!(
            "{}-seed{:016x}-env{}-ep{}.json",
            G::NAME,
            self.seed,
            self.id,
            self.episodes
        ));
        let res =
            std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&path, body.to_string()));
        if let Err(e) = res {
            eprintln!(
                "sts-env: could not write crash repro {}: {e}",
                path.display()
            );
        }
    }
}
