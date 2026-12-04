//! `sts-clonebench`: what cloning a mid-combat [`Game`] costs, in bytes and microseconds, on the
//! states a scenario file produces (the search pool's sizing question, Thread C of
//! docs/research/2026-10-02-next-steps-handoff.md).
//!
//! `sts-clonebench FILE [--episodes N] [--base-seed S] [--repeat R] [--pick random|seed]
//! [--stall-turns T] [--csv OUT]` plays episodes `S..` of the scenario file with a seeded
//! uniformly random legal policy through the env's own slot (one thread), and at every agent
//! decision measures, on the slot's engine game:
//!
//! - a fresh `Game::clone()`: the heap bytes and allocations it makes (a counting global
//!   allocator), and its time including the drop;
//! - `clone_from` into a warm slot (a `Game` that has been filled before, so its buffers have
//!   the capacity): its time and whether it still allocates;
//! - one engine step on a clone (`apply_input` of a random legal input, then
//!   `run_until_decision`): the cost of expanding one child in a lookahead.
//!
//! Times are the mean of `R` repeats per state; the summary gives percentiles over the sampled
//! states, in all and by combat turn. `--csv` writes every sampled state's row. Run it with
//! `--release` on the server (DESIGN §11: never time on the Mac).

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use sts_engine::Game;
use sts_engine::input::{Input, apply_input, legal_inputs_into};
use sts_engine::settle::run_until_decision;
use sts_env::buffers::RingStore;
use sts_env::config::EnvConfig;
use sts_env::game::EnvGame;
use sts_env::layout::ACTION_COUNT;
use sts_env::schema::DecisionKind;
use sts_env::seed::{SplitMix, splitmix64};
use sts_env::slot::EnvSlot;
use sts_env::sts::{Sampler, ScenarioPick, Scenarios, StsConfig, StsGame};

const USAGE: &str = "usage: sts-clonebench FILE [--episodes N] [--base-seed S] [--repeat R] \
                     [--pick random|seed] [--stall-turns T] [--csv OUT]";

/// Salt of the policy's stream (the same as `sts-scenarios episodes`, so the same seeds play the
/// same episodes).
const POLICY_SALT: u64 = 0x6570_6973_6f64_6573; // "episodes"

struct Counting;

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(l.size() as u64, Ordering::Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(n as u64, Ordering::Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn counters() -> (u64, u64) {
    (
        ALLOCS.load(Ordering::Relaxed),
        BYTES.load(Ordering::Relaxed),
    )
}

/// One sampled state.
#[derive(Clone, Copy, Debug, Default)]
struct Row {
    turn: i32,
    kind: u8,
    legal: u32,
    hand: u32,
    draw: u32,
    discard: u32,
    exhaust: u32,
    arena_cards: u32,
    arena_powers: u32,
    dmg_arrays: u32,
    monsters: u32,
    actions_q: u32,
    deck: u32,
    relics: u32,
    clone_bytes: u64,
    clone_allocs: u64,
    clone_ns: f64,
    clone_from_ns: f64,
    clone_from_allocs: u64,
    step_ns: f64,
    step_ok: bool,
    /// The env's own step at this state (`EnvSlot::step_no_reset`: mask, auto chain, events,
    /// encode, `hand_dmg`), measured once, as the step the episode takes.
    env_step_ns: f64,
}

const CSV_HEADER: &str = "turn,kind,legal,hand,draw,discard,exhaust,arena_cards,arena_powers,\
                          dmg_arrays,monsters,actions_q,deck,relics,clone_bytes,clone_allocs,\
                          clone_ns,clone_from_ns,clone_from_allocs,step_ns,step_ok,env_step_ns";

impl Row {
    fn csv(&self) -> String {
        format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.0},{:.0},{},{:.0},{},{:.0}",
            self.turn,
            self.kind,
            self.legal,
            self.hand,
            self.draw,
            self.discard,
            self.exhaust,
            self.arena_cards,
            self.arena_powers,
            self.dmg_arrays,
            self.monsters,
            self.actions_q,
            self.deck,
            self.relics,
            self.clone_bytes,
            self.clone_allocs,
            self.clone_ns,
            self.clone_from_ns,
            self.clone_from_allocs,
            self.step_ns,
            self.step_ok as u8,
            self.env_step_ns
        )
    }
}

/// The measurements at one decision. `warm` is the pool slot (filled before, after the first
/// state); `inputs` is a scratch for the legal inputs.
fn measure(
    g: &Game,
    warm: &mut Game,
    inputs: &mut Vec<Input>,
    rng: &mut SplitMix,
    repeat: u32,
) -> Row {
    let mut row = Row {
        turn: g.am.turn,
        hand: g.player.hand.len() as u32,
        draw: g.player.draw.len() as u32,
        discard: g.player.discard.len() as u32,
        exhaust: g.player.exhaust.len() as u32,
        arena_cards: g.cards.len() as u32,
        arena_powers: g.powers.slots.len() as u32,
        dmg_arrays: g.damage_arrays.as_raw().len() as u32,
        monsters: g.mons.list.len() as u32,
        actions_q: g.am.actions.len() as u32,
        deck: g.player.master_deck.len() as u32,
        relics: g.player.relics.len() as u32,
        ..Row::default()
    };

    // A fresh clone: heap bytes and allocations, then its time with the drop.
    let (a0, b0) = counters();
    let c = black_box(g.clone());
    let (a1, b1) = counters();
    drop(c);
    row.clone_bytes = b1 - b0;
    row.clone_allocs = a1 - a0;
    let t = Instant::now();
    for _ in 0..repeat {
        let c = black_box(g.clone());
        drop(black_box(c));
    }
    row.clone_ns = t.elapsed().as_nanos() as f64 / repeat as f64;

    // `clone_from` into the warm slot: the first fill may grow its buffers; the repeats say
    // whether a warm `clone_from` still allocates.
    warm.clone_from(g);
    let (a0, _) = counters();
    let t = Instant::now();
    for _ in 0..repeat {
        warm.clone_from(black_box(g));
        black_box(&*warm);
    }
    row.clone_from_ns = t.elapsed().as_nanos() as f64 / repeat as f64;
    let (a1, _) = counters();
    row.clone_from_allocs = (a1 - a0) / repeat as u64;

    // One engine step on a clone (the same random legal input each repeat).
    legal_inputs_into(g, inputs);
    if inputs.is_empty() {
        return row;
    }
    let input = inputs[rng.below(inputs.len() as u64) as usize];
    let mut total = 0u128;
    let mut ok = true;
    for _ in 0..repeat {
        let mut c = g.clone();
        let t = Instant::now();
        let r = catch_unwind(AssertUnwindSafe(|| {
            apply_input(&mut c, input).expect("a legal input");
            run_until_decision(&mut c);
        }));
        total += t.elapsed().as_nanos();
        black_box(&c);
        if r.is_err() {
            ok = false;
            break;
        }
    }
    row.step_ns = total as f64 / repeat as f64;
    row.step_ok = ok;
    row
}

fn random_legal(mask: &[u8; ACTION_COUNT], rng: &mut SplitMix) -> Option<i32> {
    let legal = mask.iter().filter(|&&b| b != 0).count() as u64;
    if legal == 0 {
        return None;
    }
    let mut k = rng.below(legal);
    for (a, &b) in mask.iter().enumerate() {
        if b != 0 {
            if k == 0 {
                return Some(a as i32);
            }
            k -= 1;
        }
    }
    unreachable!()
}

/// Plays `seed` and samples every agent decision. `Ok(None)`: the episode was empty.
fn play(
    env: &EnvConfig,
    sts: &StsConfig,
    seed: u64,
    warm: &mut Game,
    inputs: &mut Vec<Input>,
    repeat: u32,
    rows: &mut Vec<Row>,
) -> Result<Option<()>, String> {
    let mut slot = EnvSlot::<StsGame>::new(0, 0, sts);
    slot.set_seed_queue(&[seed]);
    let mut ring = RingStore::new(1, 1);
    let mut view = ring.view();
    let (mut out, _) = view.slot(0, None);
    let mut row = out.row(0);
    slot.reset_into(&mut row, env);
    if let Some(why) = &slot.broken {
        if slot.empty_episodes > 0 && slot.start_errors == 0 {
            return Ok(None);
        }
        return Err(format!("seed {seed}: {why}"));
    }
    let mut rng = SplitMix(splitmix64(seed ^ POLICY_SALT));
    loop {
        let kind = slot.game.decision_kind();
        let legal = slot.mask().iter().filter(|&&b| b != 0).count() as u32;
        let mut r = measure(slot.game.game(), warm, inputs, &mut rng, repeat);
        r.kind = kind as u8;
        r.legal = legal;
        let a = random_legal(slot.mask(), &mut rng)
            .ok_or_else(|| format!("seed {seed}: no legal action"))?;
        let t = Instant::now();
        let ended = slot
            .step_no_reset(a, &mut row, env)
            .map_err(|e| format!("seed {seed}: {e}"))?;
        r.env_step_ns = t.elapsed().as_nanos() as f64;
        rows.push(r);
        if ended {
            return Ok(Some(()));
        }
    }
}

fn opt<'a>(args: &'a [String], name: &str) -> Result<Option<&'a str>, String> {
    match args.iter().position(|a| a == name) {
        Some(i) => args
            .get(i + 1)
            .map(|s| Some(s.as_str()))
            .ok_or_else(|| format!("{name} needs a value")),
        None => Ok(None),
    }
}

fn num<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> Result<T, String> {
    match opt(args, name)? {
        Some(s) => s.parse().map_err(|_| format!("{name}: bad value {s:?}")),
        None => Ok(default),
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let k = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[k.min(sorted.len() - 1)]
}

struct Stat {
    name: &'static str,
    unit: &'static str,
    scale: f64,
    get: fn(&Row) -> f64,
}

const STATS: &[Stat] = &[
    Stat {
        name: "clone heap bytes",
        unit: "B",
        scale: 1.0,
        get: |r| r.clone_bytes as f64,
    },
    Stat {
        name: "clone allocations",
        unit: "",
        scale: 1.0,
        get: |r| r.clone_allocs as f64,
    },
    Stat {
        name: "clone + drop",
        unit: "us",
        scale: 1e-3,
        get: |r| r.clone_ns,
    },
    Stat {
        name: "clone_from (warm)",
        unit: "us",
        scale: 1e-3,
        get: |r| r.clone_from_ns,
    },
    Stat {
        name: "clone_from allocs",
        unit: "",
        scale: 1.0,
        get: |r| r.clone_from_allocs as f64,
    },
    Stat {
        name: "engine step on clone",
        unit: "us",
        scale: 1e-3,
        get: |r| r.step_ns,
    },
    Stat {
        name: "env step (measured once)",
        unit: "us",
        scale: 1e-3,
        get: |r| r.env_step_ns,
    },
    Stat {
        name: "legal actions",
        unit: "",
        scale: 1.0,
        get: |r| r.legal as f64,
    },
    Stat {
        name: "card arena",
        unit: "",
        scale: 1.0,
        get: |r| r.arena_cards as f64,
    },
    Stat {
        name: "power arena",
        unit: "",
        scale: 1.0,
        get: |r| r.arena_powers as f64,
    },
    Stat {
        name: "damage arrays (i32)",
        unit: "",
        scale: 1.0,
        get: |r| r.dmg_arrays as f64,
    },
    Stat {
        name: "action queue",
        unit: "",
        scale: 1.0,
        get: |r| r.actions_q as f64,
    },
    Stat {
        name: "deck",
        unit: "",
        scale: 1.0,
        get: |r| r.deck as f64,
    },
];

fn summary(title: &str, rows: &[Row]) {
    println!("\n== {title}: {} states ==", rows.len());
    if rows.is_empty() {
        return;
    }
    println!(
        "{:<22} {:>9} {:>9} {:>9} {:>9} {:>9}",
        "", "mean", "p50", "p90", "p99", "max"
    );
    let mut buf = Vec::with_capacity(rows.len());
    for s in STATS {
        buf.clear();
        buf.extend(rows.iter().map(|r| (s.get)(r) * s.scale));
        let mean = buf.iter().sum::<f64>() / buf.len() as f64;
        buf.sort_by(|a, b| a.total_cmp(b));
        let fmt = |v: f64| {
            if s.unit == "us" {
                format!("{v:.2}")
            } else {
                format!("{v:.0}")
            }
        };
        println!(
            "{:<22} {:>9} {:>9} {:>9} {:>9} {:>9} {}",
            s.name,
            fmt(mean),
            fmt(percentile(&buf, 0.5)),
            fmt(percentile(&buf, 0.9)),
            fmt(percentile(&buf, 0.99)),
            fmt(buf[buf.len() - 1]),
            s.unit
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        std::process::exit(if args.is_empty() { 2 } else { 0 });
    }
    match run(&args) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("sts-clonebench: {e}");
            std::process::exit(2);
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let file = args
        .iter()
        .enumerate()
        .find(|(i, a)| !a.starts_with("--") && (*i == 0 || !args[i - 1].starts_with("--")))
        .map(|(_, a)| a.clone())
        .ok_or_else(|| format!("FILE is required\n{USAGE}"))?;
    let episodes: u64 = num(args, "--episodes", 1000)?;
    let base: u64 = num(args, "--base-seed", 1)?;
    let repeat: u32 = num(args, "--repeat", 8)?;
    let stall_turns: u32 = num(args, "--stall-turns", 20)?;
    let pick = ScenarioPick::parse(opt(args, "--pick")?.unwrap_or("random"))?;
    let csv = opt(args, "--csv")?;
    if repeat == 0 {
        return Err("--repeat must be >= 1".into());
    }

    println!("sizes (inline bytes):");
    println!("  Game                 {}", size_of::<Game>());
    println!("  StsGame              {}", size_of::<StsGame>());
    println!("  EnvSlot<StsGame>     {}", size_of::<EnvSlot<StsGame>>());
    println!(
        "  Card                 {}",
        size_of::<sts_engine::cards::Card>()
    );
    println!(
        "  Power                {}",
        size_of::<sts_engine::powers::Power>()
    );
    println!(
        "  Monster              {}",
        size_of::<sts_engine::monsters::Monster>()
    );
    println!(
        "  Action               {}",
        size_of::<sts_engine::actions::Action>()
    );
    println!(
        "  Effect               {}",
        size_of::<sts_engine::vfx::Effect>()
    );

    let t0 = Instant::now();
    let sts = StsConfig {
        sampler: Sampler::File { pick },
        scenarios: Some(Scenarios::load(Path::new(&file), None)?),
        ..StsConfig::default()
    };
    println!(
        "\n{file}: {} rows, loaded in {:.1} s",
        sts.scenarios.as_ref().map_or(0, |s| s.len()),
        t0.elapsed().as_secs_f64()
    );
    let env = EnvConfig {
        stall_turns,
        max_start_attempts: 1,
        raise_on_illegal: true,
        crash_dir: None,
        ..EnvConfig::default()
    };

    let mut warm = Game::new(0);
    let mut inputs = Vec::with_capacity(128);
    let mut rows: Vec<Row> = Vec::new();
    let (mut played, mut empty, mut skipped) = (0u64, 0u64, 0u64);
    let t0 = Instant::now();
    let mut seed = base;
    while played + empty < episodes {
        let s = seed;
        seed += 1;
        if !StsGame::seed_allowed(s) {
            skipped += 1;
            continue;
        }
        match play(&env, &sts, s, &mut warm, &mut inputs, repeat, &mut rows)? {
            Some(()) => played += 1,
            None => empty += 1,
        }
    }
    let secs = t0.elapsed().as_secs_f64();
    println!(
        "played {played} episodes ({empty} empty, {skipped} trial seeds skipped): {} states in {secs:.1} s; \
         repeat {repeat}; stall_turns {stall_turns}; step failures {}",
        rows.len(),
        rows.iter().filter(|r| !r.step_ok).count()
    );

    summary("all decisions", &rows);
    let turn_bucket = |lo: i32, hi: i32| {
        rows.iter()
            .filter(|r| r.turn >= lo && r.turn <= hi)
            .copied()
            .collect::<Vec<_>>()
    };
    summary("turn 1", &turn_bucket(1, 1));
    summary("turns 2-3", &turn_bucket(2, 3));
    summary("turns 4-7", &turn_bucket(4, 7));
    summary("turns 8+", &turn_bucket(8, i32::MAX));
    let selects: Vec<Row> = rows
        .iter()
        .filter(|r| r.kind != DecisionKind::CombatTurn as u8)
        .copied()
        .collect();
    summary("select screens (not COMBAT_TURN)", &selects);

    if let Some(path) = csv {
        let mut f = std::io::BufWriter::new(
            std::fs::File::create(path).map_err(|e| format!("{path}: {e}"))?,
        );
        writeln!(f, "{CSV_HEADER}").map_err(|e| e.to_string())?;
        for r in &rows {
            writeln!(f, "{}", r.csv()).map_err(|e| e.to_string())?;
        }
        println!("\nwrote {} rows to {path}", rows.len());
    }
    Ok(())
}
