//! Java: com/megacrit/cardcrawl/random/Random.java — every draw game code makes on one of the 13
//! `AbstractDungeon` streams, with the call-site record of docs/contracts/traces.md §3.
//!
//! Game code never calls `g.rng.<stream>.<method>()` directly; it writes
//! `rng!(g, AiRng.random(99), site!("AbstractMonster#rollMove"))`, which calls the function of
//! the same name here. One record per outermost public call; `StsRandom::with_counter` and
//! `copy` are not routed through here, so they record nothing (§3.1). Without the `trace`
//! feature the site string is an unused argument and the recording branch does not exist.

#[cfg(feature = "trace")]
use crate::canonical::json::Value;
use crate::game::Game;
use crate::rng::Stream;

/// A call site: `<Class>#<method>` of the Java method the Rust code ports (traces.md §3.4).
pub type Site = &'static str;

/// Names the Java method a draw ports (`"AbstractMonster#rollMove"`). A plain string literal.
#[macro_export]
macro_rules! site {
    ($s:literal) => {
        $s
    };
}

/// `rng!(g, <Stream>.<method>(args..), site)`: draws on `g.rng` and records the call.
#[macro_export]
macro_rules! rng {
    ($g:expr, $stream:ident . $m:ident ( $($a:expr),* $(,)? ), $site:expr) => {
        $crate::draw::$m(&mut *$g, $crate::rng::Stream::$stream, $($a,)* $site)
    };
}

#[cfg(feature = "trace")]
fn record(
    g: &mut Game,
    s: Stream,
    method: &'static str,
    args: Vec<Value>,
    result: Value,
    site: Site,
) {
    record_as(g, s, s.java_name(), method, args, result, site);
}

/// [`record`] under `label` instead of the stream's Java field name: the `?` roll's draw on the
/// `eventRng` duplicate (`eventDup@nextRoomTransition`, traces.md §3.3 rule 4).
#[cfg(feature = "trace")]
fn record_as(
    g: &mut Game,
    s: Stream,
    label: &'static str,
    method: &'static str,
    args: Vec<Value>,
    result: Value,
    site: Site,
) {
    let counter = g.rng.get(s).counter;
    record_raw(g, label, counter, method, args, result, site);
}

/// One record under `label` with the generator's counter after the call.
#[cfg(feature = "trace")]
fn record_raw(
    g: &mut Game,
    label: &'static str,
    counter: i32,
    method: &'static str,
    args: Vec<Value>,
    result: Value,
    site: Site,
) {
    let mut m = std::collections::BTreeMap::new();
    m.insert("stream".to_string(), Value::str(label));
    m.insert("method".to_string(), Value::str(method));
    m.insert("args".to_string(), Value::Arr(args));
    m.insert("result".to_string(), result);
    m.insert("counter".to_string(), Value::Int(counter as i64));
    m.insert("site".to_string(), Value::str(site));
    g.trace.push_rng(m);
}

macro_rules! rec {
    ($g:expr, $s:expr, $method:literal, [$($arg:expr),*], $res:expr, $site:expr) => {{
        #[cfg(feature = "trace")]
        if $g.trace.opts.rng {
            record($g, $s, $method, vec![$($arg),*], $res, $site);
        }
        #[cfg(not(feature = "trace"))]
        {
            let _ = ($site, $s);
        }
    }};
}

/// The free-kill guard (`crate::free_kill`, not Java): while a detector clone records, a draw
/// with more than one possible outcome is a hidden read. Off in every real game: one branch.
/// Every draw function of this module passes here first, so it is also where a draw is marked
/// for the world-dependence signature (`crate::world`, not Java: one add; a draw with one
/// possible outcome is marked too, since it advances the stream all the same).
#[inline(always)]
fn guard(g: &mut Game, label: &'static str, multi: bool) {
    // Under a probe (`crate::move_dist`) the scripts' four `aiRng` methods return before here:
    // any other draw of a hypothetical run would move a real stream.
    assert!(
        !g.probe.on,
        "a draw on {label} that the probe does not script (crate::move_dist)"
    );
    g.world.mark(crate::world::WorldRead::Draw);
    if g.fk.on && multi {
        crate::free_kill::note_read(g, crate::free_kill::HiddenRead::Rng(label));
    }
}

/// A generator bound to no stream, labelled by its construction site (traces.md §3.3 rule 4):
/// the `?`-room duplicate of `eventRng` that `EventRoom.onPlayerEntry` throws away.
pub const EVENT_DUP_ON_PLAYER_ENTRY: &str = "eventDup@EventRoom.onPlayerEntry";

#[cfg(feature = "trace")]
fn record_labelled(
    g: &mut Game,
    label: &'static str,
    counter: i32,
    method: &'static str,
    args: Vec<Value>,
    result: Value,
    site: Site,
) {
    let mut m = std::collections::BTreeMap::new();
    m.insert("stream".to_string(), Value::str(label));
    m.insert("method".to_string(), Value::str(method));
    m.insert("args".to_string(), Value::Arr(args));
    m.insert("result".to_string(), result);
    m.insert("counter".to_string(), Value::Int(counter as i64));
    m.insert("site".to_string(), Value::str(site));
    g.trace.push_rng(m);
}

/// `random(int range)` on a local generator `r` labelled `label` (not one of `g.rng`'s streams).
pub fn random_labelled(
    g: &mut Game,
    r: &mut crate::rng::StsRandom,
    label: &'static str,
    range: i32,
    site: Site,
) -> i32 {
    guard(g, label, range != 0);
    let v = r.random(range);
    #[cfg(feature = "trace")]
    if g.trace.opts.rng {
        record_labelled(
            g,
            label,
            r.counter,
            "random(int)",
            vec![Value::Int(range as i64)],
            Value::Int(v as i64),
            site,
        );
    }
    #[cfg(not(feature = "trace"))]
    {
        let _ = (g, label, site);
    }
    v
}

/// `random(float range)` on a local generator `r` labelled `label`.
pub fn random_f_range_labelled(
    g: &mut Game,
    r: &mut crate::rng::StsRandom,
    label: &'static str,
    range: f32,
    site: Site,
) -> f32 {
    guard(g, label, range != 0.0);
    let v = r.random_f_range(range);
    #[cfg(feature = "trace")]
    if g.trace.opts.rng {
        record_labelled(
            g,
            label,
            r.counter,
            "random(float)",
            vec![Value::f32(range)],
            Value::f32(v),
            site,
        );
    }
    #[cfg(not(feature = "trace"))]
    {
        let _ = (g, label, site);
    }
    v
}

/// `random(int range)`: uniform in `[0, range]`.
pub fn random(g: &mut Game, s: Stream, range: i32, site: Site) -> i32 {
    // Not Java: a script run hypothetically draws nothing (`crate::move_dist`).
    if g.probe.on {
        return crate::move_dist::probe_int(g, s, 0, range);
    }
    guard(g, s.java_name(), range != 0);
    let r = g.rng.get_mut(s).random(range);
    rec!(
        g,
        s,
        "random(int)",
        [Value::Int(range as i64)],
        Value::Int(r as i64),
        site
    );
    r
}

/// The RNG-trace label of R-COURIER's generator (traces.md §3.3 rule 3; DESIGN §4.12).
pub const LOGIC_UNSEEDED_LABEL: &str = "logicUnseeded";

/// Not Java: the draws of R-COURIER's `logic_unseeded` a game has made, and the golden test's
/// overrides of them (`Game::unseeded`; DESIGN §4.12 R-COURIER, notes/communication-mod-notes.md
/// "The Courier"). The real game's Courier restock draws the unseeded `MathUtils.random`, which
/// no seed reproduces, so the bridge (python/sts_bridge) finds the value the game drew from the
/// card it restocked and replays the purchase with an override.
///
/// **Bridge-only.** `overrides` is empty everywhere else (the env's training, the oracle,
/// lockstep, the determinism set): then every draw returns the stream's value, and `count` and
/// `last_range` are read by nothing but the bridge's Python bindings (never dumped, observed or
/// compared), so behaviour is unchanged.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct UnseededDraws {
    /// The draws [`logic_unseeded_random`] has made in this game: the next draw's index.
    pub count: u32,
    /// The latest draw's `range` (its value lies in `0..=range`); `None` before the first.
    pub last_range: Option<i32>,
    /// `(n, k)`: draw `n` (an index as `count` counts them) returns `k` (in `0..=range`; panics
    /// otherwise) in place of the stream's value. The stream still draws, so every later draw
    /// is the one it would have been. Set by the bridge only.
    pub overrides: Vec<(u32, i32)>,
}

crate::clone_fields!(UnseededDraws {
    count,
    last_range,
    overrides,
});

impl UnseededDraws {
    /// Counts one draw of `range` whose stream value is `drawn`; returns the value the game
    /// takes: an override's for this draw, else `drawn`.
    pub fn take(&mut self, range: i32, drawn: i32) -> i32 {
        let n = self.count;
        self.count += 1;
        self.last_range = Some(range);
        match self.overrides.iter().find(|&&(i, _)| i == n) {
            None => drawn,
            Some(&(_, k)) => {
                assert!(
                    (0..=range).contains(&k),
                    "logic_unseeded override: draw {n} returns {k}, outside 0..={range}"
                );
                k
            }
        }
    }
}

/// `random(int range)` on R-COURIER's `logic_unseeded` (DESIGN §4.12: the Courier's restock pick,
/// Java's `MathUtils.random(range)` there, which the oracle's O5 serves from its own generator of
/// the same seed), recorded under [`LOGIC_UNSEEDED_LABEL`]. Not one of the 13 streams: the
/// generator is neither dumped nor counted in the light tuple's `rng`. Each draw is counted in
/// `g.unseeded`, whose bridge-only overrides may replace its value ([`UnseededDraws`]).
pub fn logic_unseeded_random(g: &mut Game, range: i32, site: Site) -> i32 {
    guard(g, LOGIC_UNSEEDED_LABEL, range != 0);
    let drawn = g.rng.logic_unseeded.random(range);
    let r = g.unseeded.take(range, drawn);
    #[cfg(feature = "trace")]
    if g.trace.opts.rng {
        let counter = g.rng.logic_unseeded.counter;
        record_raw(
            g,
            LOGIC_UNSEEDED_LABEL,
            counter,
            "random(int)",
            vec![Value::Int(range as i64)],
            Value::Int(r as i64),
            site,
        );
    }
    #[cfg(not(feature = "trace"))]
    {
        let _ = site;
    }
    r
}

/// `random(int start, int end)`.
pub fn random_range(g: &mut Game, s: Stream, start: i32, end: i32, site: Site) -> i32 {
    // Not Java: a script run hypothetically draws nothing (`crate::move_dist`).
    if g.probe.on {
        return crate::move_dist::probe_int(g, s, start, end);
    }
    guard(g, s.java_name(), start != end);
    let r = g.rng.get_mut(s).random_range(start, end);
    rec!(
        g,
        s,
        "random(int,int)",
        [Value::Int(start as i64), Value::Int(end as i64)],
        Value::Int(r as i64),
        site
    );
    r
}

/// `random(long range)`.
pub fn random_long_range(g: &mut Game, s: Stream, range: i64, site: Site) -> i64 {
    guard(g, s.java_name(), range != 0);
    let r = g.rng.get_mut(s).random_long_range(range);
    rec!(
        g,
        s,
        "random(long)",
        [Value::Int(range)],
        Value::Int(r),
        site
    );
    r
}

/// `random(long start, long end)`.
pub fn random_long_between(g: &mut Game, s: Stream, start: i64, end: i64, site: Site) -> i64 {
    guard(g, s.java_name(), start != end);
    let r = g.rng.get_mut(s).random_long_between(start, end);
    rec!(
        g,
        s,
        "random(long,long)",
        [Value::Int(start), Value::Int(end)],
        Value::Int(r),
        site
    );
    r
}

/// `randomLong()`.
pub fn random_long(g: &mut Game, s: Stream, site: Site) -> i64 {
    guard(g, s.java_name(), true);
    let r = g.rng.get_mut(s).random_long();
    rec!(g, s, "randomLong()", [], Value::Int(r), site);
    r
}

/// `randomBoolean()`.
pub fn random_boolean(g: &mut Game, s: Stream, site: Site) -> bool {
    // Not Java: a script run hypothetically draws nothing (`crate::move_dist`).
    if g.probe.on {
        return crate::move_dist::probe_bool(g, s, 0.5);
    }
    guard(g, s.java_name(), true);
    let r = g.rng.get_mut(s).random_boolean();
    rec!(g, s, "randomBoolean()", [], Value::Bool(r), site);
    r
}

/// `randomBoolean(float chance)`.
pub fn random_boolean_chance(g: &mut Game, s: Stream, chance: f32, site: Site) -> bool {
    // Not Java: a script run hypothetically draws nothing (`crate::move_dist`).
    if g.probe.on {
        return crate::move_dist::probe_bool(g, s, crate::move_dist::chance_true(chance));
    }
    // `nextFloat() < chance` with `nextFloat()` in [0, 1): one outcome unless 0 < chance < 1.
    guard(g, s.java_name(), chance > 0.0 && chance < 1.0);
    let r = g.rng.get_mut(s).random_boolean_chance(chance);
    rec!(
        g,
        s,
        "randomBoolean(float)",
        [Value::f32(chance)],
        Value::Bool(r),
        site
    );
    r
}

/// `random()`: a float in `[0, 1)`.
pub fn random_f(g: &mut Game, s: Stream, site: Site) -> f32 {
    guard(g, s.java_name(), true);
    let r = g.rng.get_mut(s).random_f();
    rec!(g, s, "random()", [], Value::f32(r), site);
    r
}

/// `random()` on `s`, recorded under `label` (traces.md §3.3 rule 4: the `?` roll's one draw on
/// the `eventRng` duplicate before `nextRoomTransition` assigns it to `eventRng`, labelled by its
/// construction site on both sides, `eventDup@nextRoomTransition`).
pub fn random_f_as(g: &mut Game, s: Stream, label: &'static str, site: Site) -> f32 {
    guard(g, label, true);
    let r = g.rng.get_mut(s).random_f();
    #[cfg(feature = "trace")]
    if g.trace.opts.rng {
        record_as(g, s, label, "random()", Vec::new(), Value::f32(r), site);
    }
    #[cfg(not(feature = "trace"))]
    {
        let _ = (label, site, s);
    }
    r
}

/// `random(float range)`.
pub fn random_f_range(g: &mut Game, s: Stream, range: f32, site: Site) -> f32 {
    guard(g, s.java_name(), range != 0.0);
    let r = g.rng.get_mut(s).random_f_range(range);
    rec!(
        g,
        s,
        "random(float)",
        [Value::f32(range)],
        Value::f32(r),
        site
    );
    r
}

/// `random(float start, float end)`.
pub fn random_f_between(g: &mut Game, s: Stream, start: f32, end: f32, site: Site) -> f32 {
    guard(g, s.java_name(), start != end);
    let r = g.rng.get_mut(s).random_f_between(start, end);
    rec!(
        g,
        s,
        "random(float,float)",
        [Value::f32(start), Value::f32(end)],
        Value::f32(r),
        site
    );
    r
}

/// `setCounter(int targetCounter)`: one record, not one per inner `randomBoolean` (§3.1).
pub fn set_counter(g: &mut Game, s: Stream, target: i32, site: Site) {
    g.world.mark(crate::world::WorldRead::Draw); // not Java: crate::world
    g.rng.get_mut(s).set_counter(target);
    rec!(
        g,
        s,
        "setCounter(int)",
        [Value::Int(target as i64)],
        Value::Null,
        site
    );
}
