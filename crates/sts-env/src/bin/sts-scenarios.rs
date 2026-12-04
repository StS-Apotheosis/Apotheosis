//! `sts-scenarios`: the engine's side of scenario files (`sts::scenario`; the log tool writes the
//! files, docs/research/2026-10-01-scenario-sampler-handoff.md).
//!
//! - `sts-scenarios content` prints one canonical JSON object (sorted keys, no whitespace): the
//!   engine's content table, so the tool reads what is ported instead of hard-coding it. `v` 1;
//!   `cards` (`{java id: {color, type, rarity, implemented, can_upgrade, can_upgrade_again}}`,
//!   the Java enum names; `can_upgrade*` are `canUpgrade()` fresh and after one upgrade), `relics`
//!   (`{tier, implemented}`), `potions` (`{rarity, implemented, noop_use}`), `encounters`
//!   (`{implemented, room}`: the room a run meets it in, `SpecRoom::of_encounter`); `equip`, what
//!   the env's `equip_relic` applies when it deals a relic (a file states these itself);
//!   `limits`, what a scenario line may hold (acts 1 to `max_act`, and to `max_combat_act` for a
//!   row a combat episode plays (TheEnding's fights); in Act 1 `floor_min`..=`floor_max` in any
//!   room, and `boss_floor` in a boss room; a later act's floors are Act 1's plus `floors_per_act`
//!   per act; `bottled_card`: a bottled relic's `card` is stored).
//! - `sts-scenarios check FILE... [--threads N] [--base-seed S] [--json OUT]` loads each file
//!   through the env's loader, then for every row builds the episode's spec as the env does (the
//!   row, with seed `S + row`, bit 62 set on a trial-name seed), starts it (`start_combat_in`,
//!   exact content; a row with `final_act` or at TheEnding's rest site, HL-ENG, as a run episode
//!   under the final act, `act::start_act_in`) and settles it to its first decision. A row fails
//!   if the start is refused, the engine errors or panics, or the combat ends before its first
//!   decision. A file the loader
//!   refuses (it stops at the first bad line) is then checked line by line instead: every line
//!   the loader would refuse is counted by its reason (`Refusal::kind`), and every good line is
//!   started as above, with the spec's own seed (no table, so no row index). It prints a summary
//!   per file (failures by kind, up to 10 line numbers each, the first message) and exits 1 on
//!   any failure.
//! - `sts-scenarios episodes FILE --n N --base-seed S --out OUT [--pick random|seed]
//!   [--episode combat|act|run] [--final-act] [--threads N]` plays episodes `S..S+N` (trial-name
//!   seeds skipped) with a seeded uniformly random legal policy through the env's own slot
//!   machinery and writes their export lines (`export_episode`, origin `env`) to OUT, for
//!   `sts-diff --inputs-file OUT`. `--episode` is the episode kind (combat by default; act and run
//!   episodes enter each row by the node rule, a run's decision cap is `RANDOM_PLAY_DECISION_CAP`);
//!   `--final-act` plays the rows' final act (HL-ENG: every row must carry it).

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use sts_engine::canonical::json::Value;
use sts_engine::cards::abstract_card;
use sts_engine::game::EngineError;
use sts_engine::game::Stop;
use sts_engine::generated::ids::{CardId, EncounterId, PotionId, RelicId};
use sts_engine::helpers::monster_helper;
use sts_engine::settle::{Decision, run_until_decision};
use sts_engine::spec::{
    ACT4_REST_FLOORS, CombatSpec, FLOORS_PER_ACT, MAX_ACT, MAX_ASCENSION, MAX_COMBAT_ACT,
    MAX_HP_SUPPORTED, SpecRoom, start_combat_in,
};
use sts_engine::trace::TraceOpts;
use sts_engine::{potions, presets, relics};
use sts_env::buffers::RingStore;
use sts_env::config::EnvConfig;
use sts_env::game::EnvGame;
use sts_env::layout::{ACTION_COUNT, MAX_POTIONS};
use sts_env::schema::Outcome;
use sts_env::seed::{SplitMix, splitmix64};
use sts_env::slot::EnvSlot;
use sts_env::sts::scenario::{
    FORMAT_VERSION, RELIC_COUNTER_RANGE, Refusal, SPEC_BOSS_FLOOR, SPEC_FLOORS, ScenarioTable,
};
use sts_env::sts::{
    BOTTLED_RELICS, COUNTER_AT_EQUIP, COUNTS_CURSES_RELIC, CURSE_AT_EQUIP, ENERGY_RELICS,
    HAND_SIZE_PLUS_2_RELIC, MAX_DECK_UPGRADES, MAX_SPEC_DECK, MAX_SPEC_RELICS,
    POTION_SLOTS_PLUS_2_RELIC, Sampler, ScenarioPick, Scenarios, StsConfig, StsGame,
};

const USAGE: &str = "usage:
  sts-scenarios content
  sts-scenarios check FILE... [--threads N] [--base-seed S] [--json OUT]
  sts-scenarios episodes FILE --n N --base-seed S --out OUT [--pick random|seed]
      [--episode combat|act|run] [--final-act] [--threads N]";

/// Salt of the `episodes` policy's stream.
const POLICY_SALT: u64 = 0x6570_6973_6f64_6573; // "episodes"

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("content") if args.len() == 1 => {
            println!("{}", content().to_canonical());
            0
        }
        Some("check") => run(check(&args[1..])),
        Some("episodes") => run(episodes(&args[1..])),
        Some("-h" | "--help") => {
            println!("{USAGE}");
            0
        }
        _ => {
            eprintln!("{USAGE}");
            2
        }
    };
    std::process::exit(code);
}

fn run(r: Result<bool, String>) -> i32 {
    match r {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(e) => {
            eprintln!("sts-scenarios: {e}");
            2
        }
    }
}

fn ids<T: Copy>(xs: &[T], name: fn(T) -> &'static str) -> Value {
    Value::Arr(xs.iter().map(|&x| Value::str(name(x))).collect())
}

fn map(entries: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Obj(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}

/// The engine's content table (module docs).
fn content() -> Value {
    let cards = map(CardId::ALL.iter().map(|&c| {
        let d = c.def();
        (
            c.java_id(),
            Value::obj([
                ("color", Value::str(d.color.java_name())),
                ("type", Value::str(d.card_type.java_name())),
                ("rarity", Value::str(d.rarity.java_name())),
                ("implemented", Value::Bool(abstract_card::is_implemented(c))),
                // `canUpgrade()` on a fresh copy and after one upgrade (Searing Blow): the log
                // tool upgrades only what the game could.
                ("can_upgrade", Value::Bool(d.can_upgrade)),
                ("can_upgrade_again", Value::Bool(d.can_upgrade_again)),
            ]),
        )
    }));
    let relics = map(RelicId::ALL.iter().map(|&r| {
        (
            r.java_id(),
            Value::obj([
                ("tier", Value::str(r.def().tier.java_name())),
                ("implemented", Value::Bool(relics::is_implemented(r))),
            ]),
        )
    }));
    let potions = map(PotionId::ALL.iter().map(|&p| {
        (
            p.java_id(),
            Value::obj([
                ("rarity", Value::str(p.def().rarity.java_name())),
                ("implemented", Value::Bool(potions::is_implemented(p))),
                (
                    "noop_use",
                    Value::Bool(presets::NOOP_USE_POTIONS.contains(&p)),
                ),
            ]),
        )
    }));
    let encounters = map(EncounterId::ALL.iter().map(|&e| {
        (
            e.java_id(),
            Value::obj([
                (
                    "implemented",
                    Value::Bool(monster_helper::is_implemented(e)),
                ),
                ("room", Value::str(SpecRoom::of_encounter(e).name())),
            ]),
        )
    }));
    let equip = Value::obj([
        ("energy", ids(&ENERGY_RELICS, RelicId::java_id)),
        (
            "hand_size_plus_2",
            ids(&[HAND_SIZE_PLUS_2_RELIC], RelicId::java_id),
        ),
        (
            "potion_slots_plus_2",
            ids(&[POTION_SLOTS_PLUS_2_RELIC], RelicId::java_id),
        ),
        ("bottled", ids(&BOTTLED_RELICS, RelicId::java_id)),
        (
            "counter_at_equip",
            map(COUNTER_AT_EQUIP
                .iter()
                .map(|&(r, c)| (r.java_id(), Value::Int(c as i64)))),
        ),
        (
            "curse_at_equip",
            map([(
                CURSE_AT_EQUIP.0.java_id(),
                Value::str(CURSE_AT_EQUIP.1.java_id()),
            )]),
        ),
        (
            "counts_curses",
            ids(&[COUNTS_CURSES_RELIC], RelicId::java_id),
        ),
    ]);
    // The floors are Act 1's; a row of a later act (M5) names that act's own (`floors_per_act`
    // later: floors 18-32 and boss 33 in Act 2, 35-49 and 50 in Act 3).
    let limits = Value::obj([
        ("max_act", Value::Int(MAX_ACT as i64)),
        ("max_combat_act", Value::Int(MAX_COMBAT_ACT as i64)),
        ("bottled_card", Value::Bool(true)),
        ("floors_per_act", Value::Int(FLOORS_PER_ACT as i64)),
        ("floor_min", Value::Int(SPEC_FLOORS.0 as i64)),
        ("floor_max", Value::Int(SPEC_FLOORS.1 as i64)),
        ("boss_floor", Value::Int(SPEC_BOSS_FLOOR as i64)),
        ("max_spec_deck", Value::Int(MAX_SPEC_DECK as i64)),
        ("max_potions", Value::Int(MAX_POTIONS as i64)),
        ("max_relics", Value::Int(MAX_SPEC_RELICS as i64)),
        ("max_deck_upgrades", Value::Int(MAX_DECK_UPGRADES as i64)),
        ("max_hp_supported", Value::Int(MAX_HP_SUPPORTED as i64)),
        ("max_ascension", Value::Int(MAX_ASCENSION as i64)),
        (
            "relic_counter_min",
            Value::Int(RELIC_COUNTER_RANGE.0 as i64),
        ),
        (
            "relic_counter_max",
            Value::Int(RELIC_COUNTER_RANGE.1 as i64),
        ),
        ("deck_misc", Value::Int(0)),
        // HL-ENG: rows may carry `final_act` (the keys held at the row's start), and Act-4 rows
        // start at TheEnding's rest site (`room` "rest", no encounter, the three keys) on these
        // floors.
        ("final_act", Value::Bool(true)),
        (
            "act4_rest_floors",
            Value::Arr(vec![
                Value::Int(*ACT4_REST_FLOORS.start() as i64),
                Value::Int(*ACT4_REST_FLOORS.end() as i64),
            ]),
        ),
    ]);
    Value::obj([
        ("v", Value::Int(FORMAT_VERSION)),
        ("cards", cards),
        ("relics", relics),
        ("potions", potions),
        ("encounters", encounters),
        ("equip", equip),
        ("limits", limits),
    ])
}

/// The value of `--name` in `args`, if given.
fn opt<'a>(args: &'a [String], name: &str) -> Result<Option<&'a str>, String> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) => args
            .get(i + 1)
            .map(|v| Some(v.as_str()))
            .ok_or(format!("{name} needs a value")),
    }
}

fn num<T: std::str::FromStr>(args: &[String], name: &str) -> Result<Option<T>, String> {
    opt(args, name)?
        .map(|v| v.parse().map_err(|_| format!("{name} {v}: not a number")))
        .transpose()
}

/// The positional arguments: everything that is not a known option or its value.
fn positional(args: &[String], options: &[&str]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if options.contains(&args[i].as_str()) {
            i += 2;
        } else if args[i].starts_with("--") {
            return Err(format!("unknown option {}\n{USAGE}", args[i]));
        } else {
            out.push(args[i].clone());
            i += 1;
        }
    }
    Ok(out)
}

fn threads(args: &[String]) -> Result<usize, String> {
    Ok(num::<usize>(args, "--threads")?
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .max(1))
}

fn panic_message(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".into())
}

/// The seed `check` starts row `row` with: `base + row`, with bit 62 set if that spells a
/// trial name.
fn check_seed(base: u64, row: usize) -> u64 {
    let s = base.wrapping_add(row as u64);
    if StsGame::seed_allowed(s) {
        s
    } else {
        s | (1 << 62)
    }
}

/// Starts `t`'s row `row` as the env would with `seed`, to its first decision: the failure's
/// kind and message, if any.
fn check_row(
    t: &ScenarioTable,
    row: usize,
    seed: u64,
    spec: &mut CombatSpec,
) -> Result<(), (&'static str, String)> {
    t.fill(row, spec);
    spec.seed = seed as i64;
    (spec.stop, spec.node) = (Stop::CombatEnd, None);
    start_check(spec)
}

/// Starts `spec`, to its first decision: the failure's kind and message, if any. A row that
/// carries the final act or starts at TheEnding's rest site (HL-ENG) is started as the env plays
/// it, a run episode under `final_act` (the node rule, `act::start_act_in`); any other row as a
/// combat (`start_combat_in`).
fn start_check(spec: &CombatSpec) -> Result<(), (&'static str, String)> {
    let r = catch_unwind(AssertUnwindSafe(|| {
        let mut g = if spec.final_act.is_some() || spec.room == SpecRoom::Rest {
            let mut s = spec.clone();
            sts_env::sts::act::start_act_in(&mut s, None, Stop::Never, TraceOpts::NONE)
        } else {
            start_combat_in(spec, None, TraceOpts::NONE)
        }
        .map_err(|e| ("refused", e.to_string()))?;
        match run_until_decision(&mut g) {
            Decision::Terminal(o) => Err((
                "ended_before_decision",
                format!(
                    "the combat ended ({}) before its first decision",
                    o.protocol_name()
                ),
            )),
            Decision::Error(EngineError::Unimplemented(w)) => {
                Err(("unimplemented", format!("unimplemented: {w}")))
            }
            Decision::Error(e) => Err(("engine_error", format!("{e:?}"))),
            _ => Ok(()),
        }
    }));
    r.unwrap_or_else(|p| Err(("panic", panic_message(&*p))))
}

/// A failed row: (row, kind, message).
type Failure = (usize, &'static str, String);

/// One file's result.
struct FileReport {
    path: PathBuf,
    rows: usize,
    ok: usize,
    refused: Option<String>,
    /// A refused file's lines (blank ones included), from its line-by-line check.
    lines: Option<u64>,
    digest: Option<u64>,
    /// The table's heap bytes.
    bytes: usize,
    /// Per kind: (count, the first lines, the first message).
    failures: BTreeMap<&'static str, (usize, Vec<u64>, String)>,
    load_secs: f64,
    check_secs: f64,
}

fn check_file(path: &Path, base: u64, threads: usize) -> FileReport {
    let t0 = Instant::now();
    let mut rep = FileReport {
        path: path.to_path_buf(),
        rows: 0,
        ok: 0,
        refused: None,
        lines: None,
        digest: None,
        bytes: 0,
        failures: BTreeMap::new(),
        load_secs: 0.0,
        check_secs: 0.0,
    };
    let t = match Scenarios::load(path, None) {
        Ok(t) => t,
        Err(e) => {
            rep.refused = Some(e);
            rep.load_secs = t0.elapsed().as_secs_f64();
            // Every line, then: the loader's refusals by kind, and the good lines started.
            let t1 = Instant::now();
            let extra = |spec: &CombatSpec| {
                start_check(spec)
                    .err()
                    .map(|(kind, message)| Refusal { kind, message })
            };
            let scan = std::fs::File::open(path)
                .map_err(|e| format!("{}: {e}", path.display()))
                .and_then(|f| ScenarioTable::scan(path, f, None, threads, &extra));
            match scan {
                Ok(s) => {
                    rep.lines = Some(s.lines);
                    rep.ok = s.good as usize;
                    rep.rows = rep.ok + s.refused.values().map(|x| x.0 as usize).sum::<usize>();
                    rep.failures = s
                        .refused
                        .into_iter()
                        .map(|(k, (n, lines, msg))| {
                            let first = format!("line {}: {msg}", lines[0]);
                            (k, (n as usize, lines, first))
                        })
                        .collect();
                }
                Err(e) => rep.refused = Some(format!("{}; {e}", rep.refused.take().unwrap())),
            }
            rep.check_secs = t1.elapsed().as_secs_f64();
            return rep;
        }
    };
    rep.load_secs = t0.elapsed().as_secs_f64();
    rep.rows = t.len();
    rep.digest = Some(t.digest());
    rep.bytes = t.heap_bytes();
    let t1 = Instant::now();
    let next = AtomicUsize::new(0);
    const CHUNK: usize = 512;
    let results: Vec<(usize, Vec<Failure>)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads.min(t.len().div_ceil(CHUNK)).max(1))
            .map(|_| {
                s.spawn(|| {
                    let mut spec = t.spec(0);
                    spec.deck.reserve(t.max_deck());
                    spec.relics.reserve(t.max_relics());
                    spec.potions.reserve(t.max_potion_slots());
                    let (mut ok, mut bad) = (0usize, Vec::new());
                    loop {
                        let k = next.fetch_add(CHUNK, Ordering::Relaxed);
                        if k >= t.len() {
                            break;
                        }
                        for row in k..(k + CHUNK).min(t.len()) {
                            match check_row(&t, row, check_seed(base, row), &mut spec) {
                                Ok(()) => ok += 1,
                                Err((kind, msg)) => bad.push((row, kind, msg)),
                            }
                        }
                    }
                    (ok, bad)
                })
            })
            .collect();
        hs.into_iter()
            .map(|h| h.join().expect("a check thread panicked"))
            .collect()
    });
    let mut bad: Vec<Failure> = Vec::new();
    for (ok, b) in results {
        rep.ok += ok;
        bad.extend(b);
    }
    bad.sort_by_key(|b| b.0);
    for (row, kind, msg) in bad {
        let e = rep
            .failures
            .entry(kind)
            .or_insert_with(|| (0, Vec::new(), format!("line {}: {msg}", t.line(row))));
        e.0 += 1;
        if e.1.len() < 10 {
            e.1.push(t.line(row));
        }
    }
    rep.check_secs = t1.elapsed().as_secs_f64();
    rep
}

fn check(args: &[String]) -> Result<bool, String> {
    let files = positional(args, &["--threads", "--base-seed", "--json"])?;
    if files.is_empty() {
        return Err(format!("check needs a FILE\n{USAGE}"));
    }
    let threads = threads(args)?;
    let base: u64 = num(args, "--base-seed")?.unwrap_or(0);
    // A row's panic is a reported failure: keep the default hook from printing each one.
    std::panic::set_hook(Box::new(|_| {}));
    let mut all_ok = true;
    let mut json = Vec::new();
    for f in &files {
        let r = check_file(Path::new(f), base, threads);
        let failed: usize = r.failures.values().map(|x| x.0).sum();
        all_ok &= r.refused.is_none() && failed == 0;
        match &r.refused {
            Some(e) => {
                println!("{f}: REFUSED: {e}");
                if let Some(lines) = r.lines {
                    println!(
                        "  every line: {lines} lines, {} scenario lines, {} ok, {failed} bad \
                         (good lines started with their own seeds; {:.2} s, {threads} threads)",
                        r.rows, r.ok, r.check_secs
                    );
                }
                for (kind, (n, lines, first)) in &r.failures {
                    let ls: Vec<String> = lines.iter().map(u64::to_string).collect();
                    println!("  {kind}: {n} (lines {}); first: {first}", ls.join(", "));
                }
            }
            None => {
                println!(
                    "{f}: {} rows, {} ok, {failed} failed (digest {:016x}; table {:.1} MiB, {:.1} \
                     bytes/row; load {:.2} s, check {:.2} s, {threads} threads)",
                    r.rows,
                    r.ok,
                    r.digest.unwrap_or(0),
                    r.bytes as f64 / (1 << 20) as f64,
                    r.bytes as f64 / r.rows.max(1) as f64,
                    r.load_secs,
                    r.check_secs
                );
                for (kind, (n, lines, first)) in &r.failures {
                    let ls: Vec<String> = lines.iter().map(u64::to_string).collect();
                    println!("  {kind}: {n} (lines {}); first: {first}", ls.join(", "));
                }
            }
        }
        json.push(serde_json::json!({
            "path": r.path.display().to_string(),
            "rows": r.rows,
            "ok": r.ok,
            "refused": r.refused,
            "lines": r.lines,
            "digest": r.digest.map(|d| format!("{d:016x}")),
            "table_bytes": r.bytes,
            "failures": r.failures.iter().map(|(k, (n, lines, first))| {
                (k.to_string(), serde_json::json!({"count": n, "lines": lines, "first": first}))
            }).collect::<serde_json::Map<_, _>>(),
            "load_secs": r.load_secs,
            "check_secs": r.check_secs,
        }));
    }
    let _ = std::panic::take_hook();
    if let Some(out) = opt(args, "--json")? {
        let v = serde_json::json!({"ok": all_ok, "base_seed": base, "files": json});
        std::fs::write(out, v.to_string() + "\n").map_err(|e| format!("{out}: {e}"))?;
    }
    Ok(all_ok)
}

/// How an `episodes` episode ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Won,
    Died,
    Escaped,
    Capped,
    Other,
    /// It ended before its first agent decision (the env skips such an episode): no line.
    Empty,
}

/// Plays `seed` under `sts` with the seeded random legal policy: the agent's actions and how
/// the episode ended.
fn play(env: &EnvConfig, sts: &StsConfig, seed: u64) -> Result<(Vec<i32>, End), String> {
    let cfg = env.episode();
    let mut slot = EnvSlot::<StsGame>::new(0, 0, sts);
    slot.set_seed_queue(&[seed]);
    let mut ring = RingStore::new(1, 1);
    let mut view = ring.view();
    let (mut out, _) = view.slot(0, None);
    let mut row = out.row(0);
    slot.reset_into(&mut row, &cfg);
    if let Some(why) = &slot.broken {
        if slot.empty_episodes > 0 && slot.start_errors == 0 {
            return Ok((Vec::new(), End::Empty));
        }
        return Err(format!("seed {seed}: {why}"));
    }
    let mut rng = SplitMix(splitmix64(seed ^ POLICY_SALT));
    let mut actions = Vec::new();
    loop {
        let legal: Vec<i32> = (0..ACTION_COUNT as i32)
            .filter(|&a| slot.is_legal(a))
            .collect();
        if legal.is_empty() {
            return Err(format!("seed {seed}: no legal action"));
        }
        let a = legal[rng.below(legal.len() as u64) as usize];
        actions.push(a);
        if slot
            .step_no_reset(a, &mut row, &cfg)
            .map_err(|e| format!("seed {seed}: {e}"))?
        {
            break;
        }
    }
    let o = *row.outcome;
    let end = if o == Outcome::CombatWon as u8
        || o == Outcome::ActEnd as u8
        || o == Outcome::Victory as u8
    {
        End::Won
    } else if o == Outcome::Death as u8 {
        End::Died
    } else if o == Outcome::Escaped as u8 {
        End::Escaped
    } else if o == Outcome::TurnCap as u8
        || o == Outcome::DecisionCap as u8
        || o == Outcome::Stalled as u8
    {
        End::Capped
    } else {
        End::Other
    };
    Ok((actions, end))
}

fn episodes(args: &[String]) -> Result<bool, String> {
    let opts = [
        "--n",
        "--base-seed",
        "--out",
        "--pick",
        "--threads",
        "--episode",
    ];
    let final_act = args.iter().any(|a| a == "--final-act");
    let rest: Vec<String> = args
        .iter()
        .filter(|a| *a != "--final-act")
        .cloned()
        .collect();
    let args = rest.as_slice();
    let files = positional(args, &opts)?;
    let [file] = files.as_slice() else {
        return Err(format!("episodes takes one FILE\n{USAGE}"));
    };
    let n: u64 = num(args, "--n")?.ok_or("--n is required")?;
    let base: u64 = num(args, "--base-seed")?.ok_or("--base-seed is required")?;
    let out = opt(args, "--out")?.ok_or("--out is required")?;
    let pick = ScenarioPick::parse(opt(args, "--pick")?.unwrap_or("random"))?;
    let threads = threads(args)?;
    let episode = sts_env::sts::Episode::parse(opt(args, "--episode")?.unwrap_or("combat"))?;
    let sts = StsConfig {
        episode,
        // The tool's own switch, whatever the env's default: `--final-act` or not.
        final_act: Some(final_act),
        sampler: Sampler::File { pick },
        scenarios: Some(Scenarios::load(Path::new(file), None)?),
        ..StsConfig::default()
    };
    sts.validate()?;
    let env = EnvConfig {
        raise_on_illegal: true,
        decision_cap: if episode == sts_env::sts::Episode::Run {
            sts_env::sts::RANDOM_PLAY_DECISION_CAP
        } else {
            EnvConfig::default().decision_cap
        },
        ..EnvConfig::default()
    };
    let next = AtomicUsize::new(0);
    type Played = (u64, Result<Option<(String, End)>, String>);
    let mut results: Vec<Played> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads.min(n as usize).max(1))
            .map(|_| {
                s.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed) as u64;
                        if i >= n {
                            break;
                        }
                        let seed = base.wrapping_add(i);
                        if !StsGame::seed_allowed(seed) {
                            done.push((i, Ok(None)));
                            continue;
                        }
                        let r = play(&env, &sts, seed).and_then(|(actions, end)| {
                            if end == End::Empty {
                                return Ok(Some((String::new(), end)));
                            }
                            sts_env::sts::export::export_episode(&env, &sts, seed, &actions)
                                .map(|line| Some((line, end)))
                        });
                        done.push((i, r));
                    }
                    done
                })
            })
            .collect();
        hs.into_iter()
            .flat_map(|h| h.join().expect("an episode thread panicked"))
            .collect()
    });
    results.sort_by_key(|r| r.0);
    let mut text = String::new();
    let (mut won, mut died, mut escaped, mut capped, mut other) = (0, 0, 0, 0, 0);
    let (mut skipped, mut empty) = (0, 0);
    let mut errors = Vec::new();
    for (_, r) in results {
        match r {
            Ok(None) => skipped += 1,
            Ok(Some((_, End::Empty))) => empty += 1,
            Ok(Some((line, end))) => {
                text += &line;
                text.push('\n');
                match end {
                    End::Won => won += 1,
                    End::Died => died += 1,
                    End::Escaped => escaped += 1,
                    End::Capped => capped += 1,
                    End::Other | End::Empty => other += 1,
                }
            }
            Err(e) => errors.push(e),
        }
    }
    std::fs::write(out, &text).map_err(|e| format!("{out}: {e}"))?;
    println!(
        "{file}: {} episodes written to {out}: {won} won, {died} died, {escaped} escaped, \
         {capped} capped, {other} other; skipped {skipped} trial seeds and {empty} episodes \
         that ended before their first decision; {} failed",
        won + died + escaped + capped + other,
        errors.len()
    );
    for e in errors.iter().take(10) {
        println!("  {e}");
    }
    Ok(errors.is_empty())
}
