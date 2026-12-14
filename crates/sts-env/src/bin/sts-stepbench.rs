//! `sts-stepbench`: `VecEnvCore::step` on the production's own workload, without a network (the
//! simulator's step speed, docs/research/2026-11-10-sim-step-speed-handoff.md). It replays
//! recorded games (each a seed and its whole decision log: a fastgen part's `games.parquet`,
//! flattened by `runs/analysis/2026-11-10-simspeed/games_bin.py`) through env groups driven as
//! `sts_train.fastgen` drives them: per group a `VecEnvCore<StsGame>` with its own thread pool and
//! a 2-slot ring, a seed queue per env (the running game's seed and the next one's), `reset(0)`,
//! then `step(actions, 1 - slot)` group after group; an env whose game ends takes the next
//! unplayed game. The env's config is fastgen's (A20 Heart runs from Neow, the play rules, the
//! free-kill export, the stall rules; `--config-repr` prints it for a check against the Python
//! env's `config_repr()`).
//!
//! A replay is a check too: every game must end at its log's last action and nowhere else, with
//! its own seed and no illegal action, or the bench stops there.
//!
//! - **Timing** (the default): `--warm` untimed steps of each group (the games spread over the
//!   acts: fastgen's steady state starts near step 1,500), then `--steps` timed ones: the time of
//!   each call, rows a second, microseconds a row, thread-microseconds a row (wall x threads /
//!   rows) and the process's CPU time a row.
//! - **`--hash FILE`**: no timing; every game's rows hashed as its env wrote them (every
//!   observation table, the events, the end's flags and `ep_stats`), one line a finished game
//!   (`game hash decisions`, sorted by game): the same file before and after a change means the
//!   same bytes. A game's hash does not depend on the envs, the groups or the threads.
//! - **The profile** (built with `--features prof`): the step's time by section and the
//!   distribution of single env steps by class (`sts_env::prof`), and per call the busiest
//!   thread's time against the mean (the split's balance).
//!
//! `sts-stepbench --games FILE --scenarios FILE [--envs 8192] [--groups 2] [--threads 28]
//! [--warm 1500] [--steps 200] [--chunk 0] [--max-games 60000] [--hash FILE] [--calls FILE]
//! [--free-kill 1] [--config-repr]`
//!
//! `--chunk C` sets the split's minimum envs per work item (`VecEnvCore::set_chunk`; 0, the
//! default, is the env's own: `vec_env::auto_chunk` at each call; 32 was the env's before
//! 2026-11-10).
//!
//! The games must last: an env whose game ends once the file's games are all handed out plays on
//! with its first legal action, uncounted (fastgen's tail), and the timing is no longer the
//! production's; the timing says how many such env steps its window held (`idle`), and should
//! say none (2 x 8,192 envs use about 15 games a step: 60,000 games last ~1,800 steps).
//!
//! Run it with `--release` and mimalloc, as the extension module is built (`cargo run --release
//! -p sts-env --features mimalloc --bin sts-stepbench -- ...`); each thread count in its own
//! process.

use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use sts_env::buffers::RingStore;
use sts_env::config::EnvConfig;
use sts_env::layout::ACTION_COUNT;
use sts_env::prof;
use sts_env::schema::{EP_STATS, EVENTS, es};
use sts_env::sts::{Episode, Sampler, ScenarioPick, Scenarios, StsConfig, StsGame};
use sts_env::vec_env::VecEnvCore;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const USAGE: &str = "usage: sts-stepbench --games FILE --scenarios FILE [--envs N] [--groups G] \
                     [--threads T] [--warm W] [--steps S] [--chunk C] [--max-games K] \
                     [--hash FILE] [--calls FILE] [--free-kill 0|1] [--config-repr]";

const NONE: u32 = u32::MAX;

fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn num<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    opt(args, name).map_or(default, |s| {
        s.parse()
            .unwrap_or_else(|_| panic!("{name}: bad value {s:?}\n{USAGE}"))
    })
}

/// fastgen's env (`fastgen.env_config_of` on the production's `--env-config`): A20 runs from
/// Neow with the final act, every play rule at its default (on), the free-kill export and the
/// gold escrow, the run caps, the stall rule by new bests at 20 turns, the revive fights' cap at
/// 50, the within-turn guard at 15 plays, caps scored as deaths.
fn configs(path: &Path, free_kill: bool) -> (EnvConfig, StsConfig) {
    let content = StsConfig::parse_content("masked:implemented").unwrap();
    let scenarios = Scenarios::load(path, content.as_deref()).expect("the scenario file");
    let sts = StsConfig {
        sampler: Sampler::File {
            pick: ScenarioPick::Seed,
        },
        scenarios: Some(scenarios),
        episode: Episode::Run,
        content,
        neow_fraction: 1.0,
        neow_ascension: vec![20, 20],
        final_act: Some(true),
        free_kill,
        gold_escrow: true,
        ..StsConfig::default()
    };
    sts.validate().expect("the config");
    let env = EnvConfig {
        decision_cap: sts_env::sts::RUN_DECISION_CAP,
        turn_cap: sts_env::sts::RUN_TURN_CAP,
        stall_turns: 20,
        stall_best: true,
        revive_turn_cap: 50,
        turn_stall_plays: 15,
        caps_lose: true,
        raise_on_illegal: false,
        ..EnvConfig::default()
    };
    (env, sts)
}

/// The recorded games: each its seed and its decision log.
struct Games {
    seeds: Vec<u64>,
    /// Game `g`'s actions are `acts[starts[g]..starts[g + 1]]`.
    starts: Vec<usize>,
    acts: Vec<i16>,
}

impl Games {
    /// Reads `games_bin.py`'s file: `STSGAMES`, a `u32` version (1), a `u32` zero, a `u64`
    /// count, then per game its seed (`u64`), its length (`u32`) and its actions (`i16` each),
    /// all little-endian; at most `max` games.
    fn load(path: &Path, max: usize) -> Games {
        let mut f = std::io::BufReader::with_capacity(
            1 << 22,
            std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
        );
        let mut head = [0u8; 24];
        f.read_exact(&mut head).expect("the games file's header");
        assert_eq!(&head[..8], b"STSGAMES", "not a games file");
        assert_eq!(u32::from_le_bytes(head[8..12].try_into().unwrap()), 1);
        let count = u64::from_le_bytes(head[16..24].try_into().unwrap()) as usize;
        let n = count.min(max);
        let mut g = Games {
            seeds: Vec::with_capacity(n),
            starts: vec![0],
            acts: Vec::new(),
        };
        let mut buf = Vec::new();
        for _ in 0..n {
            let mut h = [0u8; 12];
            f.read_exact(&mut h).expect("a game's header");
            g.seeds.push(u64::from_le_bytes(h[..8].try_into().unwrap()));
            let len = u32::from_le_bytes(h[8..12].try_into().unwrap()) as usize;
            buf.resize(len * 2, 0);
            f.read_exact(&mut buf).expect("a game's actions");
            g.acts.extend(
                buf.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes(*b)),
            );
            g.starts.push(g.acts.len());
        }
        g
    }
    fn len(&self) -> usize {
        self.seeds.len()
    }
    fn log(&self, g: u32) -> &[i16] {
        &self.acts[self.starts[g as usize]..self.starts[g as usize + 1]]
    }
}

fn mix(h: u64, x: u64) -> u64 {
    let mut z = (h ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z ^= z >> 32;
    z = z.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    z ^ (z >> 29)
}

/// One env group: its core, its ring and its games.
struct Group {
    core: VecEnvCore<StsGame>,
    ring: RingStore,
    n: usize,
    /// The slot holding the envs' current observations.
    si: usize,
    /// Per env: the running game, the queued one, the running game's decisions so far.
    cur: Vec<u32>,
    pend: Vec<u32>,
    t: Vec<u32>,
    acts: Vec<i32>,
    /// `--hash`: per env the running game's hash so far.
    hash: Vec<u64>,
}

impl Group {
    /// Env `i`'s observation tables at slot `s`, hashed.
    fn obs_hash(&self, s: usize, i: usize) -> u64 {
        use sts_env::buffers::OBS_ELEMS;
        use sts_env::derive::row_hash;
        let k = s * self.n + i;
        let o = &self.ring.obs;
        let mut h = 0x5EED_u64;
        let mut t = 0usize;
        macro_rules! table {
            ($f:ident) => {
                let e = OBS_ELEMS[t];
                h = mix(h, row_hash(&o.$f[k * e..(k + 1) * e], 0) ^ t as u64);
                t += 1;
            };
        }
        table!(scalars);
        table!(cards);
        table!(cards_b);
        table!(hand_dmg);
        table!(monsters);
        table!(powers);
        table!(potions);
        table!(options);
        table!(relics);
        table!(map);
        table!(mask);
        table!(paths);
        table!(bags);
        table!(cards_draw);
        table!(next_hand);
        table!(act_deck);
        table!(orbs);
        table!(intents);
        table!(counts);
        table!(hashes);
        assert_eq!(t, OBS_ELEMS.len(), "every observation table hashed");
        h
    }

    /// Env `i`'s ring-only fields at slot `s`, hashed.
    fn ring_hash(&self, s: usize, i: usize) -> u64 {
        use sts_env::derive::row_hash;
        let k = s * self.n + i;
        let r = &self.ring;
        let mut h = row_hash(&r.events[k * EVENTS..(k + 1) * EVENTS], 0);
        h = mix(
            h,
            row_hash(&r.ep_stats[k * EP_STATS..(k + 1) * EP_STATS], 0),
        );
        let flags = r.terminated[k] as u64
            | (r.truncated[k] as u64) << 8
            | (r.outcome[k] as u64) << 16
            | (r.error_code[k] as u64) << 24
            | (r.final_ref[k] as u16 as u64) << 32;
        mix(h, flags)
    }
}

/// The process's CPU seconds (user + system, all threads).
fn cpu_seconds() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let Some(close) = s.rfind(')') else {
        return 0.0;
    };
    let f: Vec<&str> = s[close + 2..].split(' ').collect();
    let num = |i: usize| {
        f.get(i - 3)
            .and_then(|x| x.parse::<u64>().ok())
            .unwrap_or(0)
    };
    (num(14) + num(15)) as f64 / 100.0
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() - 1) as f64 * q).round() as usize]
}

/// The histogram's `q` quantile in microseconds (a bucket's geometric middle).
fn hist_quantile(h: &[u64; prof::BUCKETS], q: f64) -> f64 {
    let total: u64 = h.iter().sum();
    if total == 0 {
        return 0.0;
    }
    let want = (total as f64 * q).ceil() as u64;
    let mut seen = 0u64;
    for (b, &c) in h.iter().enumerate() {
        seen += c;
        if seen >= want {
            return 2f64.powf((b as f64 + 0.5) / 2.0) / 1e3;
        }
    }
    0.0
}

fn print_profile(s: &prof::Snapshot, decisions: u64) {
    let d = decisions.max(1) as f64;
    let step = s.ns[prof::Sec::Step as usize].max(1) as f64;
    println!("\n== profile: the step by section (per agent decision, all threads) ==");
    println!(
        "{:<22} {:>10} {:>8} {:>10} {:>10}",
        "section", "us/dec", "share", "calls/dec", "ns/call"
    );
    for i in 0..prof::SECTIONS {
        let ns = s.ns[i] as f64;
        let c = s.count[i] as f64;
        println!(
            "{:<22} {:>10.3} {:>7.1}% {:>10.3} {:>10.0}",
            prof::NAMES[i],
            ns / d / 1e3,
            100.0 * ns / step,
            c / d,
            if c > 0.0 { ns / c } else { 0.0 }
        );
    }
    println!("\n== profile: single env steps by class ==");
    println!(
        "{:<10} {:>8} {:>8} {:>9} {:>9} {:>9} {:>9} {:>9} {:>10}",
        "class", "steps", "time", "mean us", "p50", "p90", "p99", "p99.9", "max us"
    );
    let all_n: u64 = s.class_count.iter().sum();
    let all_ns: u64 = s.class_ns.iter().sum();
    for c in 0..prof::CLASSES {
        let n = s.class_count[c];
        if n == 0 {
            continue;
        }
        let h = &s.class_hist[c];
        println!(
            "{:<10} {:>7.2}% {:>7.1}% {:>9.2} {:>9.1} {:>9.1} {:>9.1} {:>9.1} {:>10.1}",
            prof::CLASS_NAMES[c],
            100.0 * n as f64 / all_n.max(1) as f64,
            100.0 * s.class_ns[c] as f64 / all_ns.max(1) as f64,
            s.class_ns[c] as f64 / n as f64 / 1e3,
            hist_quantile(h, 0.5),
            hist_quantile(h, 0.9),
            hist_quantile(h, 0.99),
            hist_quantile(h, 0.999),
            s.class_max_ns[c] as f64 / 1e3
        );
    }
    let mut all = [0u64; prof::BUCKETS];
    for h in &s.class_hist {
        for (a, &x) in all.iter_mut().zip(h.iter()) {
            *a += x;
        }
    }
    println!(
        "{:<10} {:>7.2}% {:>7.1}% {:>9.2} {:>9.1} {:>9.1} {:>9.1} {:>9.1}",
        "all",
        100.0,
        100.0,
        all_ns as f64 / all_n.max(1) as f64 / 1e3,
        hist_quantile(&all, 0.5),
        hist_quantile(&all, 0.9),
        hist_quantile(&all, 0.99),
        hist_quantile(&all, 0.999)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return;
    }
    let scenarios = PathBuf::from(opt(&args, "--scenarios").expect(USAGE));
    let free_kill = num::<u32>(&args, "--free-kill", 1) != 0;
    let (env_cfg, sts) = configs(&scenarios, free_kill);
    if args.iter().any(|a| a == "--config-repr") {
        println!("{env_cfg:?} {sts:?}");
        return;
    }
    let n: usize = num(&args, "--envs", 8192);
    let groups: usize = num(&args, "--groups", 2);
    let threads: usize = num(&args, "--threads", 28);
    let warm: usize = num(&args, "--warm", 1500);
    let steps: usize = num(&args, "--steps", 200);
    let chunk: usize = num(&args, "--chunk", 0);
    let chunk_name = if chunk == 0 {
        "auto".to_string()
    } else {
        chunk.to_string()
    };
    let max_games: usize = num(&args, "--max-games", 60_000);
    let hash_out = opt(&args, "--hash").map(PathBuf::from);
    let calls_out = opt(&args, "--calls").map(PathBuf::from);

    let t_load = Instant::now();
    let games = Games::load(Path::new(opt(&args, "--games").expect(USAGE)), max_games);
    assert!(
        games.len() >= 2 * n * groups,
        "{} games for {} envs: too few (each env holds a running game and a queued one)",
        games.len(),
        n * groups
    );
    eprintln!(
        "sts-stepbench: {} games ({} decisions) loaded in {:.1} s; {groups} x {n} envs, \
         {threads} threads a group, chunk {chunk_name}, free_kill {free_kill}, prof {}",
        games.len(),
        games.acts.len(),
        t_load.elapsed().as_secs_f64(),
        prof::ENABLED
    );

    // ---- the groups, each env's running game and its queued one (fastgen's order) ----
    let mut gs: Vec<Group> = (0..groups)
        .map(|g| {
            let mut core =
                VecEnvCore::new(n, Some(threads), g as u64, env_cfg.clone(), sts.clone())
                    .expect("core");
            core.set_chunk(chunk);
            Group {
                core,
                ring: RingStore::new(2, n),
                n,
                si: 0,
                cur: vec![NONE; n],
                pend: vec![NONE; n],
                t: vec![0; n],
                acts: vec![0; n],
                hash: vec![0; n],
            }
        })
        .collect();
    let mut nxt = 0u32;
    for g in &mut gs {
        for i in 0..n {
            g.cur[i] = nxt;
            nxt += 1;
        }
    }
    for g in &mut gs {
        for i in 0..n {
            g.pend[i] = nxt;
            nxt += 1;
            let q = [
                games.seeds[g.cur[i] as usize],
                games.seeds[g.pend[i] as usize],
            ];
            g.core.set_seed_queue(i, &q).expect("seed queue");
        }
        g.core.reset(&mut g.ring.view(), 0).expect("reset");
    }
    let hashing = hash_out.is_some();
    if hashing {
        for g in &mut gs {
            for i in 0..n {
                g.hash[i] = mix(0, g.obs_hash(0, i));
            }
        }
    }

    let mut finished: Vec<(u32, u64, u32)> = Vec::new(); // (game, hash, decisions)
    let mut call_ns: Vec<(u32, u64, u64, u64)> = Vec::new(); // (group, wall, busy sum, busy max)
    let mut rows = 0u64;
    let mut idle = 0u64; // env steps without a game (the file's games ran out)
    let mut games_done = 0u64;
    let mut t_timed = Instant::now();
    let mut cpu0 = cpu_seconds();
    let total = if hashing { steps } else { warm + steps };
    let first_timed = if hashing { usize::MAX } else { warm };
    let mut busy_prev: Vec<u64> = Vec::new();
    for step in 0..total {
        if step == first_timed {
            prof::reset();
            busy_prev = prof::thread_busy_ns();
            rows = 0;
            idle = 0;
            games_done = 0;
            cpu0 = cpu_seconds();
            t_timed = Instant::now();
        }
        for (gi, g) in gs.iter_mut().enumerate() {
            let si = g.si;
            let so = 1 - si;
            for i in 0..n {
                g.acts[i] = if g.cur[i] != NONE {
                    games.log(g.cur[i])[g.t[i] as usize] as i32
                } else {
                    // An env out of games plays on with its first legal action (fastgen's tail).
                    let k = si * n + i;
                    g.ring.obs.mask[k * ACTION_COUNT..(k + 1) * ACTION_COUNT]
                        .iter()
                        .position(|&b| b != 0)
                        .unwrap_or(0) as i32
                };
            }
            let t0 = Instant::now();
            g.core
                .step(&g.acts, &mut g.ring.view(), so, None)
                .expect("step");
            let wall = t0.elapsed().as_nanos() as u64;
            if step >= first_timed {
                let (mut sum, mut max) = (0u64, 0u64);
                if prof::ENABLED {
                    let busy = prof::thread_busy_ns();
                    for (k, &b) in busy.iter().enumerate() {
                        let d = b - busy_prev.get(k).copied().unwrap_or(0);
                        sum += d;
                        max = max.max(d);
                    }
                    busy_prev = busy;
                }
                call_ns.push((gi as u32, wall, sum, max));
            }
            // ---- the step's bookkeeping: the games that ended, the envs' next games ----
            for i in 0..n {
                let k = so * n + i;
                let done = g.ring.terminated[k] != 0 || g.ring.truncated[k] != 0;
                let game = g.cur[i];
                if game == NONE {
                    idle += 1;
                    continue;
                }
                rows += 1;
                assert_eq!(
                    g.ring.error_code[k], 0,
                    "group {gi} env {i} game {game} decision {}: error code {} (action {})",
                    g.t[i], g.ring.error_code[k], g.acts[i]
                );
                let len = games.log(game).len() as u32;
                g.t[i] += 1;
                if hashing {
                    g.hash[i] = mix(g.hash[i], g.ring_hash(so, i));
                }
                if !done {
                    assert!(
                        g.t[i] < len,
                        "group {gi} env {i} game {game}: its log's {len} actions played and the \
                         game goes on"
                    );
                    if hashing {
                        g.hash[i] = mix(g.hash[i], g.obs_hash(so, i));
                    }
                    continue;
                }
                assert_eq!(
                    g.t[i], len,
                    "group {gi} env {i} game {game}: ended after {} of its log's {len} actions",
                    g.t[i]
                );
                let st = &g.ring.ep_stats[k * EP_STATS..(k + 1) * EP_STATS];
                let seed = st[es::SEED_LO] as u32 as u64 | (st[es::SEED_HI] as u32 as u64) << 32;
                assert_eq!(
                    seed, games.seeds[game as usize],
                    "group {gi} env {i} game {game}: played another seed"
                );
                games_done += 1;
                if hashing {
                    finished.push((game, g.hash[i], len));
                }
                g.cur[i] = g.pend[i];
                g.pend[i] = NONE;
                g.t[i] = 0;
                if hashing && g.cur[i] != NONE {
                    // The new game's first observation is the done row's.
                    g.hash[i] = mix(0, g.obs_hash(so, i));
                }
                if (nxt as usize) < games.len() {
                    g.pend[i] = nxt;
                    g.core
                        .set_seed_queue(i, &[games.seeds[nxt as usize]])
                        .expect("seed queue");
                    nxt += 1;
                }
            }
            g.si = so;
        }
    }
    let seconds = t_timed.elapsed().as_secs_f64();
    let cpu = cpu_seconds() - cpu0;

    if let Some(path) = hash_out {
        finished.sort_unstable();
        let mut w = BufWriter::new(std::fs::File::create(&path).expect("the hash file"));
        let mut all = 0u64;
        for &(game, h, len) in &finished {
            writeln!(w, "{game} {h:016x} {len}").unwrap();
            all = mix(all, mix(game as u64, h));
        }
        println!(
            "hash: {} games finished in {steps} steps of {groups} x {n} envs, {rows} decisions; \
             digest {all:016x}; {}",
            finished.len(),
            path.display()
        );
        return;
    }

    // ---- the timing ----
    let mut wall: Vec<f64> = call_ns.iter().map(|c| c.1 as f64 / 1e6).collect();
    let in_calls: f64 = wall.iter().sum::<f64>() / 1e3;
    let mean_ms = wall.iter().sum::<f64>() / wall.len().max(1) as f64;
    wall.sort_by(|a, b| a.total_cmp(b));
    let per_row_us = in_calls * 1e6 / rows.max(1) as f64;
    println!(
        "\n== timing: {groups} x {n} envs, {threads} threads, chunk {chunk_name} (now {}), steps \
         {warm}..{} ==",
        gs[0].core.chunk(),
        warm + steps
    );
    if idle > 0 {
        println!(
            "WARNING: {idle} env steps in the window had no game (the file's games ran out): they \
             cost time and are not rows; give more games or fewer steps"
        );
    }
    println!(
        "calls {}: mean {mean_ms:.3} ms, min {:.3}, p10 {:.3}, p50 {:.3}, p90 {:.3}, max {:.3}",
        wall.len(),
        wall.first().copied().unwrap_or(0.0),
        quantile(&wall, 0.1),
        quantile(&wall, 0.5),
        quantile(&wall, 0.9),
        wall.last().copied().unwrap_or(0.0)
    );
    println!(
        "rows {rows} ({games_done} games ended, {:.1} decisions a game's end); in step calls \
         {in_calls:.2} s of {seconds:.2} s",
        rows as f64 / games_done.max(1) as f64
    );
    println!(
        "step: {:.0} rows/s, {per_row_us:.3} us a row, {:.2} thread-us a row; CPU {:.2} us a row",
        rows as f64 / in_calls,
        per_row_us * threads as f64,
        cpu * 1e6 / rows.max(1) as f64
    );
    if prof::ENABLED {
        let s = prof::snapshot();
        let sum: f64 = call_ns.iter().map(|c| c.2 as f64).sum::<f64>() / 1e6;
        let max: f64 = call_ns.iter().map(|c| c.3 as f64).sum::<f64>() / 1e6;
        let calls = call_ns.len().max(1) as f64;
        println!(
            "balance (a call's mean, ms): wall {mean_ms:.3}; the threads' busy sum / threads \
             {:.3} (the ideal); the busiest thread {:.3}",
            sum / calls / threads as f64,
            max / calls
        );
        print_profile(&s, rows);
        // The intents table's cache (schema 2.1): one lookup a monster that writes rows at
        // each combat encode, the warm-up's included.
        let (hits, misses) = sts_env::sts::intents::stats::snapshot();
        println!(
            "intents cache: {hits} hits, {misses} recomputes ({:.2}% of {} lookups recompute)",
            100.0 * misses as f64 / (hits + misses).max(1) as f64,
            hits + misses
        );
    }
    if let Some(path) = calls_out {
        let mut w = BufWriter::new(std::fs::File::create(&path).expect("the calls file"));
        writeln!(w, "group wall_ns busy_sum_ns busy_max_ns").unwrap();
        for c in &call_ns {
            writeln!(w, "{} {} {} {}", c.0, c.1, c.2, c.3).unwrap();
        }
    }
    println!(
        "{{\"envs\": {n}, \"groups\": {groups}, \"threads\": {threads}, \"chunk\": {chunk}, \"idle\": {idle}, \
         \"free_kill\": {free_kill}, \"prof\": {}, \"warm\": {warm}, \"steps\": {steps}, \
         \"rows\": {rows}, \"games_done\": {games_done}, \"call_ms_mean\": {mean_ms:.4}, \
         \"call_ms_p50\": {:.4}, \"call_ms_min\": {:.4}, \"us_per_row\": {per_row_us:.4}, \
         \"thread_us_per_row\": {:.3}, \"cpu_us_per_row\": {:.3}, \"rows_per_s\": {:.0}}}",
        prof::ENABLED,
        quantile(&wall, 0.5),
        wall.first().copied().unwrap_or(0.0),
        per_row_us * threads as f64,
        cpu * 1e6 / rows.max(1) as f64,
        rows as f64 / in_calls
    );
}
