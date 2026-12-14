//! Section timers for the step's profile (the cargo feature `prof`; `sts-stepbench --prof`).
//!
//! Without the feature every function here is empty and inlined away: the call sites cost
//! nothing and the env's output never depends on them. With it, each worker thread keeps its own
//! totals (one clock read per mark, `std::time::Instant`: about 20-25 ns each, so a profiled
//! step is a few percent slower and the smallest sections read high), and [`snapshot`] sums them.
//!
//! - **Sections** ([`Sec`]): a [`Lap`] is started where a stretch of work begins and marked at
//!   each boundary; a mark adds the time since the last one to its section. Sections nest by
//!   name only: a parent's lap runs over its children's (`step` holds everything; the report
//!   prints the tree).
//! - **Steps** ([`step_done`]): each env step's whole time by class ([`StepClass`]): the count,
//!   the sum, the maximum and a histogram by half octaves of nanoseconds.
//! - **Threads** ([`thread_busy_ns`]): the time each worker spent inside env steps, for the
//!   split's balance (a call ends when its busiest thread does).

/// The profile's sections. A name's `/` marks its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Sec {
    /// `EnvSlot::step`, whole (the autoreset included).
    Step,
    /// The agent's action: `apply_counted` (the game's apply and the mask's refresh).
    ApplyAgent,
    /// The auto chain's actions: `apply_counted` per auto step.
    ApplyAuto,
    /// The auto chain's own work between applies: the stall rule's and the guard's signatures,
    /// the caps, the choice of the auto action.
    Chain,
    /// `EnvSlot::encode_masked`, whole.
    Encode,
    /// An episode's start (`start_episode`: the game's reset, the first settle; its encode
    /// counts under `Encode`).
    Start,
    // ---- inside the game's apply (`StsGame::apply`) ----
    /// `refresh_legal` when stale (`mask::mask_into` and the flags), wherever it is called from.
    Legal,
    /// The step's before-snapshot and its events (`before`, `events_since`: two marks an
    /// apply).
    Events,
    /// The engine: `input::apply_input` and `run_until_decision`.
    Engine,
    // ---- inside the encode ----
    /// `encode::encode`: the row's zeroing.
    EncZero,
    /// The scalars and the monster rows' order.
    EncScalars,
    /// The card rows (the hand, the piles' groups, the draw odds and `next_hand`).
    EncCards,
    /// Monsters and powers.
    EncMonsters,
    /// Potions and relics.
    EncItems,
    /// The options.
    EncOptions,
    /// The map table.
    EncMap,
    /// The paths table.
    EncPaths,
    /// The bags.
    EncBags,
    /// The act-deck table.
    EncActDeck,
    /// The intents table and its sums (`sts::intents::write`: `P(next)` when not cached).
    EncIntents,
    /// The free-kill detector (`refresh_fk` when stale).
    FreeKill,
    /// `hand_dmg`.
    HandDmg,
    /// `derive::write_counts`.
    Counts,
    /// `derive::write_hashes`.
    Hashes,
    // ---- inside an episode's start ----
    /// `StsGame::reset`: the spec, the new game (`new_run_opts` or `start_act_in`).
    ResetNew,
    /// `StsGame::reset`: `run_until_decision` to the first decision.
    ResetSettle,
}

pub const SECTIONS: usize = Sec::ResetSettle as usize + 1;

pub const NAMES: [&str; SECTIONS] = [
    "step",
    "step/apply_agent",
    "step/apply_auto",
    "step/chain",
    "step/encode",
    "step/start",
    "apply/legal",
    "apply/events",
    "apply/engine",
    "encode/zero",
    "encode/scalars",
    "encode/cards",
    "encode/monsters",
    "encode/items",
    "encode/options",
    "encode/map",
    "encode/paths",
    "encode/bags",
    "encode/act_deck",
    "encode/intents",
    "encode/free_kill",
    "encode/hand_dmg",
    "encode/counts",
    "encode/hashes",
    "start/new",
    "start/settle",
];

/// What an env step was, for the distribution of step times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum StepClass {
    /// A PLAY or potion verb at a COMBAT_TURN decision.
    Play,
    /// END_TURN.
    EndTurn,
    /// A step at a select inside a combat (HAND_SELECT, GRID_SELECT, CARD_CHOICE).
    Select,
    /// A step at a MAP decision.
    Map,
    /// Any other out-of-combat decision.
    Other,
    /// A step that ended its episode (the next episode's start is in its time).
    Reset,
}

pub const CLASSES: usize = StepClass::Reset as usize + 1;
pub const CLASS_NAMES: [&str; CLASSES] = ["play", "end_turn", "select", "map", "other", "reset"];
/// Histogram buckets: half octaves of nanoseconds (bucket `b` holds times in
/// `[2^(b/2), 2^((b+1)/2))` ns).
pub const BUCKETS: usize = 64;

/// The totals over every thread since the last [`reset`].
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub ns: [u64; SECTIONS],
    pub count: [u64; SECTIONS],
    pub class_ns: [u64; CLASSES],
    pub class_count: [u64; CLASSES],
    pub class_max_ns: [u64; CLASSES],
    pub class_hist: Vec<[u64; BUCKETS]>,
}

#[cfg(feature = "prof")]
mod on {
    use super::{BUCKETS, CLASSES, SECTIONS, Sec, Snapshot, StepClass};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::time::Instant;

    /// One thread's totals. Atomics so [`super::snapshot`] may read them from another thread;
    /// each is written by its own thread alone (a load and a store, no locked instruction).
    struct Local {
        ns: [AtomicU64; SECTIONS],
        count: [AtomicU64; SECTIONS],
        class_ns: [AtomicU64; CLASSES],
        class_count: [AtomicU64; CLASSES],
        class_max: [AtomicU64; CLASSES],
        hist: [[AtomicU64; BUCKETS]; CLASSES],
        busy: AtomicU64,
    }

    static ALL: Mutex<Vec<&'static Local>> = Mutex::new(Vec::new());

    fn register() -> &'static Local {
        let l: &'static Local = Box::leak(Box::new(Local {
            ns: [const { AtomicU64::new(0) }; SECTIONS],
            count: [const { AtomicU64::new(0) }; SECTIONS],
            class_ns: [const { AtomicU64::new(0) }; CLASSES],
            class_count: [const { AtomicU64::new(0) }; CLASSES],
            class_max: [const { AtomicU64::new(0) }; CLASSES],
            hist: [const { [const { AtomicU64::new(0) }; BUCKETS] }; CLASSES],
            busy: AtomicU64::new(0),
        }));
        ALL.lock().expect("prof registry").push(l);
        l
    }

    thread_local! {
        static LOCAL: &'static Local = register();
    }

    #[inline]
    fn bump(a: &AtomicU64, by: u64) {
        a.store(a.load(Relaxed) + by, Relaxed);
    }

    #[derive(Clone, Copy)]
    pub struct Lap(Instant);

    impl Lap {
        #[inline]
        pub fn start() -> Lap {
            Lap(Instant::now())
        }
        /// Adds the time since the last mark (or the start) to `sec` and starts the next lap.
        #[inline]
        pub fn mark(&mut self, sec: Sec) {
            let now = Instant::now();
            let ns = now.duration_since(self.0).as_nanos() as u64;
            self.0 = now;
            LOCAL.with(|l| {
                bump(&l.ns[sec as usize], ns);
                bump(&l.count[sec as usize], 1);
            });
        }
        /// The whole step's time since `self` started, by class (and the thread's busy time).
        #[inline]
        pub fn step_done(self, class: StepClass) {
            let ns = self.0.elapsed().as_nanos() as u64;
            let c = class as usize;
            let b = if ns < 2 {
                0
            } else {
                // Half octaves: 2 * log2(ns), the odd bucket when above sqrt(2) * 2^k.
                let k = 63 - ns.leading_zeros() as usize;
                let half = (ns as u128 * ns as u128) >= (1u128 << (2 * k + 1));
                (2 * k + half as usize).min(BUCKETS - 1)
            };
            LOCAL.with(|l| {
                bump(&l.ns[Sec::Step as usize], ns);
                bump(&l.count[Sec::Step as usize], 1);
                bump(&l.class_ns[c], ns);
                bump(&l.class_count[c], 1);
                if ns > l.class_max[c].load(Relaxed) {
                    l.class_max[c].store(ns, Relaxed);
                }
                bump(&l.hist[c][b], 1);
                bump(&l.busy, ns);
            });
        }
    }

    pub fn snapshot() -> Snapshot {
        let mut s = Snapshot {
            class_hist: vec![[0; BUCKETS]; CLASSES],
            ..Snapshot::default()
        };
        for l in ALL.lock().expect("prof registry").iter() {
            for i in 0..SECTIONS {
                s.ns[i] += l.ns[i].load(Relaxed);
                s.count[i] += l.count[i].load(Relaxed);
            }
            for c in 0..CLASSES {
                s.class_ns[c] += l.class_ns[c].load(Relaxed);
                s.class_count[c] += l.class_count[c].load(Relaxed);
                s.class_max_ns[c] = s.class_max_ns[c].max(l.class_max[c].load(Relaxed));
                for b in 0..BUCKETS {
                    s.class_hist[c][b] += l.hist[c][b].load(Relaxed);
                }
            }
        }
        s
    }

    pub fn reset() {
        for l in ALL.lock().expect("prof registry").iter() {
            for i in 0..SECTIONS {
                l.ns[i].store(0, Relaxed);
                l.count[i].store(0, Relaxed);
            }
            for c in 0..CLASSES {
                l.class_ns[c].store(0, Relaxed);
                l.class_count[c].store(0, Relaxed);
                l.class_max[c].store(0, Relaxed);
                for b in 0..BUCKETS {
                    l.hist[c][b].store(0, Relaxed);
                }
            }
            l.busy.store(0, Relaxed);
        }
    }

    pub fn thread_busy_ns() -> Vec<u64> {
        ALL.lock()
            .expect("prof registry")
            .iter()
            .map(|l| l.busy.load(Relaxed))
            .collect()
    }
}

#[cfg(not(feature = "prof"))]
mod off {
    use super::{Sec, Snapshot, StepClass};

    #[derive(Clone, Copy)]
    pub struct Lap;

    impl Lap {
        #[inline(always)]
        pub fn start() -> Lap {
            Lap
        }
        #[inline(always)]
        pub fn mark(&mut self, _sec: Sec) {}
        #[inline(always)]
        pub fn step_done(self, _class: StepClass) {}
    }

    pub fn snapshot() -> Snapshot {
        Snapshot::default()
    }
    pub fn reset() {}
    pub fn thread_busy_ns() -> Vec<u64> {
        Vec::new()
    }
}

#[cfg(not(feature = "prof"))]
pub use off::{Lap, reset, snapshot, thread_busy_ns};
#[cfg(feature = "prof")]
pub use on::{Lap, reset, snapshot, thread_busy_ns};

/// Whether the timers are compiled in.
pub const ENABLED: bool = cfg!(feature = "prof");
