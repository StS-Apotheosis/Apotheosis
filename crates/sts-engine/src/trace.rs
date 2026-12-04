//! Java: com/megacrit/cardcrawl/actions/GameActionManager.java (the four removals of
//! `getNextAction`, :178/:182/:326/:363) and com/megacrit/cardcrawl/random/Random.java (every
//! public draw) — the dequeue and RNG call traces of docs/contracts/traces.md.
//!
//! Recording is observation only: it never changes game or RNG state. Without the `trace` cargo
//! feature [`Trace`] is a zero-sized type and the record builders are compiled away (the call
//! sites use the [`trace_dequeue!`](crate::trace_dequeue) macro and [`crate::draw`], whose
//! recording branch is `#[cfg(feature = "trace")]`). With the feature, each trace is also
//! switched on per game ([`TraceOpts`], the protocol's `opts.trace` / `opts.rng_trace`), so a
//! traced build that does not ask for records does not accumulate them.

use crate::canonical::json::Value;

/// Which traces a game records (only with the `trace` feature).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TraceOpts {
    /// Dequeue records (`opts.trace`).
    pub dequeue: bool,
    /// RNG call records (`opts.rng_trace`).
    pub rng: bool,
}

impl TraceOpts {
    pub const ALL: TraceOpts = TraceOpts {
        dequeue: true,
        rng: true,
    };
    pub const NONE: TraceOpts = TraceOpts {
        dequeue: false,
        rng: false,
    };
}

/// The per-`Game` trace buffers. The driver drains them after every applied input
/// ([`Trace::take_dequeue`], [`Trace::take_rng`]); `seq` counts across the whole episode.
#[cfg(feature = "trace")]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trace {
    pub opts: TraceOpts,
    pub dequeue: Vec<Value>,
    pub rng: Vec<Value>,
    pub dequeue_seq: i64,
    pub rng_seq: i64,
}

/// Without the `trace` feature the buffers do not exist.
#[cfg(not(feature = "trace"))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trace;

impl Trace {
    /// Whether this build can record traces.
    pub const COMPILED: bool = cfg!(feature = "trace");

    /// Empty buffers, both `seq` counters at 0, recording off.
    pub fn new() -> Trace {
        #[cfg(feature = "trace")]
        {
            Trace::default()
        }
        #[cfg(not(feature = "trace"))]
        {
            Trace
        }
    }

    /// Resets the buffers and both `seq` counters and sets what to record (episode start).
    pub fn reset(&mut self, opts: TraceOpts) {
        *self = Trace::new();
        #[cfg(feature = "trace")]
        {
            self.opts = opts;
        }
        #[cfg(not(feature = "trace"))]
        {
            let _ = opts;
        }
    }

    /// Takes the dequeue records produced since the last call.
    pub fn take_dequeue(&mut self) -> Vec<Value> {
        #[cfg(feature = "trace")]
        {
            std::mem::take(&mut self.dequeue)
        }
        #[cfg(not(feature = "trace"))]
        {
            Vec::new()
        }
    }

    /// Takes the RNG records produced since the last call.
    pub fn take_rng(&mut self) -> Vec<Value> {
        #[cfg(feature = "trace")]
        {
            std::mem::take(&mut self.rng)
        }
        #[cfg(not(feature = "trace"))]
        {
            Vec::new()
        }
    }

    #[cfg(feature = "trace")]
    pub(crate) fn push_dequeue(&mut self, mut rec: std::collections::BTreeMap<String, Value>) {
        rec.insert("seq".into(), Value::Int(self.dequeue_seq));
        self.dequeue_seq += 1;
        self.dequeue.push(Value::Obj(rec));
    }

    #[cfg(feature = "trace")]
    pub(crate) fn push_rng(&mut self, mut rec: std::collections::BTreeMap<String, Value>) {
        rec.insert("seq".into(), Value::Int(self.rng_seq));
        self.rng_seq += 1;
        self.rng.push(Value::Obj(rec));
    }
}

/// Emits a dequeue record built by `$build` (an expression of type
/// `BTreeMap<String, Value>`, evaluated only with the `trace` feature and only when the game
/// records dequeues).
#[macro_export]
#[doc(hidden)]
macro_rules! trace_dequeue {
    ($g:expr, $build:expr) => {{
        #[cfg(feature = "trace")]
        {
            if $g.trace.opts.dequeue {
                let rec = $build;
                $g.trace.push_dequeue(rec);
            }
        }
    }};
}
