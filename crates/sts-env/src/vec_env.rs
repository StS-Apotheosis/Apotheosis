//! `VecEnvCore`: N independent envs stepped in parallel on a dedicated rayon pool (DESIGN §8).
//!
//! - Work is split into pieces of at least [`VecEnvCore::chunk`] envs ([`auto_chunk`]: [`CHUNK`]
//!   envs where a call's thread time an env is small, as few as a thread's share of the call in
//!   [`PIECES_PER_THREAD`] pieces where it is large); rayon's work stealing absorbs reset and
//!   auto-chain stragglers. A
//!   call ends when its last piece does, so a piece is kept small against a thread's share of
//!   the call: with pieces of 32 envs a run env's call (some 50-100 us an env) ended a piece's
//!   worth of work late, about 2 ms (1,024 envs on 28 threads: 7.1 ms a call against 4.2 with
//!   pieces of 8, the ideal 4.0 and 3.1; the fastgen profile of 2026-11-10). The pieces follow
//!   the last call's measured cost, so they differ from call to call and box to box; the bytes
//!   never do.
//! - Envs share nothing: an env's trajectory depends only on its state, its actions, its seed
//!   queue and its config, and its final-pool slot is a per-env counter modulo `Kf`. So the
//!   buffers are byte-identical for any thread count.
//! - Each env step runs under `catch_unwind`; a panic becomes `ENGINE_ERROR` for that env only.
//!   Starting an episode is isolated separately (see [`crate::slot`]): episodes that end or
//!   panic before their first agent decision are counted and skipped.

use crate::buffers::{FinalPool, ObsBlockRef, Ring, StepBlock, StepRow};
use crate::config::EnvConfig;
use crate::game::{EnvGame, StaticTables};
use crate::search::SearchPool;
use crate::slot::EnvSlot;
use rayon::iter::ParallelIterator;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The most envs a rayon work item is kept whole at by default ([`auto_chunk`]): DESIGN §8's
/// flat 32, the piece before any call is measured and wherever a call's thread time an env is
/// small.
pub const CHUNK: usize = 32;

/// The pieces a thread's share of a call is split into by default, where the step's cost allows
/// pieces that small ([`auto_chunk`]).
pub const PIECES_PER_THREAD: usize = 32;

/// The least work a piece is worth splitting off for, in thread-nanoseconds ([`auto_chunk`]): a
/// split and a steal cost a fraction of a microsecond.
pub const PIECE_NS: u64 = 100_000;

/// The default minimum envs per rayon work item for `n` envs on `threads` threads whose last
/// call cost `env_ns` thread-nanoseconds an env (wall x threads / envs; 0: not measured yet): a
/// thread's share of the call in [`PIECES_PER_THREAD`] pieces, but no piece under [`PIECE_NS`] of
/// that time and none over [`CHUNK`] envs. A run env at 50 us a step: 8,192 envs on 28 threads
/// 9, 4,096 on 22 5, 1,024 on 28 2; before the first measured call, [`CHUNK`]. The measure is
/// the call's whole thread time, the pool's wake-up and its idle threads included, so on many
/// threads a cheap game's pieces shrink too (the review's probe, 16 threads: a combat env 5-8
/// envs a piece, the placeholder game 6-9; their calls 0.66-1.03x those of pieces of 32); on one
/// thread a piece is [`CHUNK`].
pub fn auto_chunk(n: usize, threads: usize, env_ns: u64) -> usize {
    let least = if env_ns == 0 {
        CHUNK
    } else {
        (PIECE_NS.div_ceil(env_ns) as usize).clamp(1, CHUNK)
    };
    (n / (threads.max(1) * PIECES_PER_THREAD)).clamp(least, CHUNK)
}

const INTERNAL: &str = "internal error: the env layer panicked (not the game)";

/// Harness-level errors (per-env problems go into `error_code` instead).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// Buffers or arguments do not match the env (shape, slot index, action count).
    Buffer(String),
    /// `step` before the first `reset`.
    NotReset,
    /// `raise_on_illegal` is set and env `env` got the masked-out action `action`. No env was
    /// stepped.
    IllegalAction {
        env: usize,
        action: i32,
    },
    /// Env `env` could not start an episode (`reason`); `reset` retries.
    Broken {
        env: usize,
        reason: String,
    },
    ThreadPool(String),
    /// An `EnvConfig` value no episode could satisfy.
    Config(String),
    /// A search pool call that could not run (a slot id that does not exist, is broken or was
    /// released, a root that cannot be determinized, a slot named twice in one call).
    Pool(String),
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreError::Buffer(s) => write!(f, "buffer error: {s}"),
            CoreError::NotReset => write!(f, "step() called before reset()"),
            CoreError::IllegalAction { env, action } => {
                write!(f, "illegal action {action} for env {env}")
            }
            CoreError::Broken { env, reason } => {
                write!(
                    f,
                    "env {env} has no episode: {reason}; call reset() to retry"
                )
            }
            CoreError::ThreadPool(s) => write!(f, "thread pool: {s}"),
            CoreError::Config(s) => write!(f, "config: {s}"),
            CoreError::Pool(s) => write!(f, "search pool: {s}"),
        }
    }
}

impl std::error::Error for CoreError {}

/// A contiguous group of envs and their rows, splittable for rayon.
struct Work<'e, 'b, G: EnvGame> {
    envs: &'e mut [EnvSlot<G>],
    acts: &'e [i32],
    out: StepBlock<'b>,
    prev: Option<ObsBlockRef<'b>>,
    fin: Option<FinalPool<'b>>,
}

impl<'e, 'b, G: EnvGame> Work<'e, 'b, G> {
    fn split_at(self, k: usize) -> (Self, Self) {
        let (e0, e1) = self.envs.split_at_mut(k);
        let (a0, a1) = if self.acts.is_empty() {
            (self.acts, self.acts)
        } else {
            self.acts.split_at(k)
        };
        let (o0, o1) = self.out.split_at(k);
        let (p0, p1) = match self.prev {
            Some(p) => {
                let (x, y) = p.split_at(k);
                (Some(x), Some(y))
            }
            None => (None, None),
        };
        let (f0, f1) = match self.fin {
            Some(f) => {
                let (x, y) = f.split_at(k);
                (Some(x), Some(y))
            }
            None => (None, None),
        };
        (
            Work {
                envs: e0,
                acts: a0,
                out: o0,
                prev: p0,
                fin: f0,
            },
            Work {
                envs: e1,
                acts: a1,
                out: o1,
                prev: p1,
                fin: f1,
            },
        )
    }

    fn step_all(mut self, cfg: &EnvConfig) {
        for i in 0..self.envs.len() {
            let env = &mut self.envs[i];
            let a = self.acts[i];
            let mut row = self.out.row(i);
            let prev = self.prev.map(|p| p.row(i));
            let mut fin = self.fin.as_mut().map(|f| f.env(i));
            // `EnvSlot::step` isolates game panics itself; this only catches env-layer bugs.
            let r = catch_unwind(AssertUnwindSafe(|| {
                env.step(a, &mut row, prev, fin.as_mut(), cfg)
            }));
            if r.is_err() {
                env.broken = Some(INTERNAL.into());
            }
        }
    }

    fn reset_all(mut self, cfg: &EnvConfig) {
        for i in 0..self.envs.len() {
            let env = &mut self.envs[i];
            let mut row = self.out.row(i);
            if catch_unwind(AssertUnwindSafe(|| env.reset_into(&mut row, cfg))).is_err() {
                env.broken = Some(INTERNAL.into());
            }
        }
    }
}

/// Runs `f` over pieces of `work` (of at least `chunk` envs) in parallel on the current rayon
/// pool.
fn drive<'e, 'b, G: EnvGame>(
    work: Work<'e, 'b, G>,
    chunk: usize,
    f: impl Fn(Work<'e, 'b, G>) + Sync + Send,
) {
    rayon::iter::split(work, move |w| {
        let n = w.envs.len();
        if n <= chunk {
            (w, None)
        } else {
            let mid = ((n / chunk) / 2).max(1) * chunk;
            let (a, b) = w.split_at(mid);
            (a, Some(b))
        }
    })
    .for_each(f);
}

pub struct VecEnvCore<G: EnvGame> {
    pub(crate) envs: Vec<EnvSlot<G>>,
    pub(crate) threads: rayon::ThreadPool,
    num_threads: usize,
    /// Minimum envs per rayon work item of `reset` and `step`; 0 (the default): [`auto_chunk`]
    /// at each call.
    chunk: usize,
    /// The last `step` call's cost an env in thread-nanoseconds (wall x threads / envs; 0 before
    /// the first): what [`auto_chunk`] sizes the next call's pieces by. Never read by a game.
    env_ns: u64,
    pub cfg: EnvConfig,
    pub(crate) game_cfg: G::Config,
    /// The search pool's slots' configuration ([`EnvGame::pool_config`]; boxed: the real game's
    /// is several hundred bytes, and `sts-py` keeps the core inline in an enum).
    pub(crate) pool_cfg: Box<G::Config>,
    pub(crate) master_seed: u64,
    /// The search pool (`crate::search`): waves of cloned slots.
    pub(crate) search: SearchPool<G>,
    /// The ring slot written by the last `reset`/`step`: its rows are the "last good
    /// observation" for the ENGINE_ERROR path.
    last_slot: Option<usize>,
}

impl<G: EnvGame> VecEnvCore<G> {
    /// `num_threads = None` uses the machine's available parallelism (to be replaced by the
    /// value measured by the sts thread sweep, §11).
    pub fn new(
        num_envs: usize,
        num_threads: Option<usize>,
        master_seed: u64,
        cfg: EnvConfig,
        game_cfg: G::Config,
    ) -> Result<Self, CoreError> {
        if num_envs == 0 {
            return Err(CoreError::Buffer("num_envs must be > 0".into()));
        }
        cfg.validate().map_err(CoreError::Config)?;
        let num_threads = num_threads
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
            .max(1);
        let threads = rayon::ThreadPoolBuilder::new()
            .num_threads(num_threads)
            .thread_name(|i| format!("sts-env-{i}"))
            .build()
            .map_err(|e| CoreError::ThreadPool(e.to_string()))?;
        let envs = (0..num_envs)
            .map(|i| EnvSlot::new(i as u64, master_seed, &game_cfg))
            .collect();
        Ok(Self {
            envs,
            threads,
            num_threads,
            chunk: 0,
            env_ns: 0,
            cfg,
            pool_cfg: Box::new(G::pool_config(&game_cfg)),
            game_cfg,
            master_seed,
            search: SearchPool::new(),
            last_slot: None,
        })
    }

    pub fn num_envs(&self) -> usize {
        self.envs.len()
    }
    pub fn num_threads(&self) -> usize {
        self.num_threads
    }
    /// Sets the minimum envs per rayon work item of `reset` and `step`; 0 is the default
    /// ([`auto_chunk`] at each call). The buffers are the same bytes for any value (module docs).
    pub fn set_chunk(&mut self, chunk: usize) {
        self.chunk = chunk;
    }
    /// The minimum envs per rayon work item of the next call.
    pub fn chunk(&self) -> usize {
        if self.chunk == 0 {
            auto_chunk(self.envs.len(), self.num_threads, self.env_ns)
        } else {
            self.chunk
        }
    }
    pub fn master_seed(&self) -> u64 {
        self.master_seed
    }
    pub fn game_config(&self) -> &G::Config {
        &self.game_cfg
    }
    pub fn env(&self, i: usize) -> &EnvSlot<G> {
        &self.envs[i]
    }
    pub fn env_mut(&mut self, i: usize) -> &mut EnvSlot<G> {
        &mut self.envs[i]
    }
    /// Panics caught so far, in `step` (`ENGINE_ERROR` rows) and while starting episodes.
    pub fn engine_errors(&self) -> u64 {
        self.envs.iter().map(|e| e.engine_errors).sum()
    }
    /// The part of [`Self::engine_errors`] raised while starting episodes (no ring row).
    pub fn start_errors(&self) -> u64 {
        self.envs.iter().map(|e| e.start_errors).sum()
    }
    /// Episodes skipped because they ended before their first agent decision.
    pub fn empty_episodes(&self) -> u64 {
        self.envs.iter().map(|e| e.empty_episodes).sum()
    }
    /// Seeds skipped because the game refuses them ([`EnvGame::seed_allowed`]).
    pub fn refused_seeds(&self) -> u64 {
        self.envs.iter().map(|e| e.refused_seeds).sum()
    }
    /// Each env's current episode's seed ([`EnvSlot::seed`]), into `out` (`N` entries): the
    /// episode whose decision the ring's newest slot holds (after a done step, the new one's).
    /// O(N), no game state read.
    pub fn episode_seeds(&self, out: &mut [u64]) {
        for (o, e) in out.iter_mut().zip(&self.envs) {
            *o = e.seed();
        }
    }
    /// Episodes the within-turn guard ended (`EnvConfig::turn_stall_plays`; their outcome is
    /// `STALLED`, as the turn-counting rule's).
    pub fn play_stalls(&self) -> u64 {
        self.envs.iter().map(|e| e.play_stalls).sum()
    }
    pub fn static_tables(&self) -> StaticTables {
        G::static_tables(&self.game_cfg)
    }
    pub fn schema_json(&self) -> String {
        crate::schema::schema_value(G::NAME, &G::static_tables(&self.game_cfg)).to_string()
    }

    /// Forget which ring slot holds the last observation (call when a new ring is bound).
    pub fn invalidate_last_slot(&mut self) {
        self.last_slot = None;
    }

    /// Queues seeds for env `i`'s next episodes (evaluation ordering, §8).
    pub fn set_seed_queue(&mut self, i: usize, seeds: &[u64]) -> Result<(), CoreError> {
        let n = self.envs.len();
        self.envs
            .get_mut(i)
            .ok_or_else(|| CoreError::Buffer(format!("env {i} out of range (N = {n})")))?
            .set_seed_queue(seeds);
        Ok(())
    }

    /// Python has gathered the final pool: overflow counting restarts.
    pub fn release_final_pool(&mut self) {
        for e in &mut self.envs {
            e.release_final_pool();
        }
    }

    fn check_ring(&self, ring: &Ring<'_>, slot: usize) -> Result<(), CoreError> {
        if ring.n != self.envs.len() {
            return Err(CoreError::Buffer(format!(
                "ring has N = {}, env has N = {}",
                ring.n,
                self.envs.len()
            )));
        }
        ring.check().map_err(CoreError::Buffer)?;
        if slot >= ring.t {
            return Err(CoreError::Buffer(format!(
                "out_slot {slot} out of range (T = {})",
                ring.t
            )));
        }
        Ok(())
    }

    fn check_broken(&self) -> Result<(), CoreError> {
        match self
            .envs
            .iter()
            .enumerate()
            .find_map(|(i, e)| Some((i, e.broken.as_ref()?)))
        {
            Some((env, reason)) => Err(CoreError::Broken {
                env,
                reason: reason.clone(),
            }),
            None => Ok(()),
        }
    }

    /// Runs `f` on env `i` and its row of ring slot `slot` between two calls (a state edit that
    /// re-reads its decision: `sts::replay::edit_decision`). `slot` must be the one the last
    /// `reset` or `step` wrote, the row that holds the env's current decision; refused otherwise,
    /// as an env not started or broken is.
    pub fn with_row<R>(
        &mut self,
        ring: &mut Ring<'_>,
        i: usize,
        slot: usize,
        f: impl FnOnce(&mut EnvSlot<G>, &mut StepRow<'_>, &EnvConfig) -> R,
    ) -> Result<R, CoreError> {
        self.check_ring(ring, slot)?;
        let n = self.envs.len();
        if i >= n {
            return Err(CoreError::Buffer(format!("env {i} out of range (N = {n})")));
        }
        self.check_broken()?;
        if !self.envs[i].is_started() {
            return Err(CoreError::NotReset);
        }
        if self.last_slot != Some(slot) {
            return Err(CoreError::Buffer(format!(
                "slot {slot} does not hold the envs' current decisions (the last call wrote {:?})",
                self.last_slot
            )));
        }
        let (mut out, _) = ring.slot(slot, None);
        let mut row = out.row(i);
        Ok(f(&mut self.envs[i], &mut row, &self.cfg))
    }

    /// Starts a new episode in every env and writes the first observations into `out_slot`.
    /// Errors (after writing every other env) if an env could not start one.
    pub fn reset(&mut self, ring: &mut Ring<'_>, out_slot: usize) -> Result<(), CoreError> {
        self.check_ring(ring, out_slot)?;
        let chunk = self.chunk();
        let (out, _) = ring.slot(out_slot, None);
        let work = Work {
            envs: &mut self.envs,
            acts: &[],
            out,
            prev: None,
            fin: None,
        };
        let cfg = &self.cfg;
        self.threads
            .install(|| drive(work, chunk, |w| w.reset_all(cfg)));
        self.last_slot = Some(out_slot);
        self.check_broken()
    }

    /// Steps every env with `acts[i]` and writes the next observations, events, done flags,
    /// `ep_stats` and `final_ref` into `out_slot` (same-step autoreset).
    pub fn step(
        &mut self,
        acts: &[i32],
        ring: &mut Ring<'_>,
        out_slot: usize,
        fin: Option<&mut FinalPool<'_>>,
    ) -> Result<(), CoreError> {
        let n = self.envs.len();
        self.check_ring(ring, out_slot)?;
        if acts.len() != n {
            return Err(CoreError::Buffer(format!(
                "got {} actions for {n} envs",
                acts.len()
            )));
        }
        if let Some(f) = &fin {
            f.check(n).map_err(CoreError::Buffer)?;
        }
        self.check_broken()?;
        if self.envs.iter().any(|e| !e.is_started()) {
            return Err(CoreError::NotReset);
        }
        if self.cfg.raise_on_illegal
            && let Some((env, &action)) = acts
                .iter()
                .enumerate()
                .find(|&(i, &a)| !self.envs[i].is_legal(a))
        {
            return Err(CoreError::IllegalAction { env, action });
        }
        let chunk = self.chunk();
        let prev_slot = self.last_slot.filter(|&p| p < ring.t && p != out_slot);
        let (out, prev) = ring.slot(out_slot, prev_slot);
        let work = Work {
            envs: &mut self.envs,
            acts,
            out,
            prev,
            fin: fin.map(|f| f.reborrow()),
        };
        let cfg = &self.cfg;
        let started = std::time::Instant::now();
        self.threads
            .install(|| drive(work, chunk, |w| w.step_all(cfg)));
        // The call's cost an env, for the next call's pieces (`auto_chunk`; at least 1: measured).
        self.env_ns = ((started.elapsed().as_nanos() as u64)
            .saturating_mul(self.num_threads as u64)
            / n as u64)
            .max(1);
        self.last_slot = Some(out_slot);
        self.check_broken()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pieces_follow_the_share_and_the_cost() {
        // Not measured yet, or a call under PIECE_NS / CHUNK of thread time an env: the flat 32.
        assert_eq!(auto_chunk(8192, 28, 0), CHUNK);
        assert_eq!(auto_chunk(4096, 24, 1_000), CHUNK);
        assert_eq!(auto_chunk(256, 16, 200), CHUNK);
        // A run env's step (50 us an env): a thread's share in 32 pieces, none under 100 us.
        assert_eq!(auto_chunk(8192, 28, 50_000), 9);
        assert_eq!(auto_chunk(4096, 22, 50_000), 5);
        assert_eq!(auto_chunk(1024, 28, 50_000), 2);
        assert_eq!(auto_chunk(1024, 28, 200_000), 1);
        // One thread's share is the whole call: the cap; and the bounds hold at the edges.
        assert_eq!(auto_chunk(4096, 1, 50_000), CHUNK);
        assert_eq!(auto_chunk(1, 64, 50_000), 2);
        assert_eq!(auto_chunk(1, 0, u64::MAX), 1);
        for (n, t, ns) in [
            (1, 1, 1),
            (7, 3, 10_000),
            (100_000, 2, 3),
            (33, 64, 999_999),
        ] {
            assert!((1..=CHUNK).contains(&auto_chunk(n, t, ns)), "{n} {t} {ns}");
        }
    }
}
