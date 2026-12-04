//! `sts-poolbench`: where the search pool's time goes on act episodes (the pool speed work,
//! `env/pool-speed`). It builds a `VecEnvCore<StsGame>` with the training configuration's env
//! (a scenario file, act episodes, masked content, 15% Neow starts, the stall rule at 20),
//! plays every env a few uniformly random legal steps, and then:
//!
//! - **`sizes`:** the bytes a pool slot copies: `size_of` of the slot, the game and every
//!   engine `Game` field, and each field's heap (bytes and allocations of its `clone()`, by
//!   a counting allocator over mimalloc), in combat and out of it; the live heap per pool slot.
//! - **`leaf`:** one thread, per leaf: the copy (`EnvSlot::copy_episode_from`) into a cold child
//!   slot, the step (`step_leaf`, which encodes), the encode alone (and its derived tables,
//!   schema 1.23, timed again on their own) and the row's `zero()`, with
//!   the copy's allocation count; by root kind.
//! - **`calls`:** the pool calls at each `--threads` count: `pool_roots` over every env,
//!   `pool_expand` of every legal (root, action) pair in chunks of each `--chunks` size,
//!   `pool_step` of the live children, and the encode alone (`pool_step` of the children still
//!   live with an illegal action each: the env's ILLEGAL_ACTION path clears the ring fields and
//!   writes the observation, and the slot does not move; a row-write proxy rather than the encoder
//!   alone: it includes the mask copy, `hand_dmg`'s damage previews in combat, `derive::write` and the
//!   batch check's slot lookups, the same in both trees); wall ms, ns per row, CPU time per row
//!   (user and system, all threads, from `/proc/self/stat`) and minor page faults per row; plus
//!   the sequential share (the batch check's slot lookups).
//!
//! `sts-poolbench --scenarios FILE [--envs 4096] [--threads 1,16,96] [--warm 8] [--seed 1]
//! [--reps 5] [--chunks 0,8192,1024,64] [--parts sizes,leaf,calls] [--leaf-roots 512] [--worlds 1]
//! [--config act|run]`
//!
//! `--config act` (the default) is the configuration above; `--config run` is the live training
//! recipe's env (`tools/b300/recipe.sh`'s `RR_TRAIN_CFG` with `ppo.py`'s defaults): run episodes
//! with the final act, half from Neow at A20, the free-kill export (a pool slot never computes
//! it), the run caps (30 turns, 3,000 decisions), the stall rule at 20 turns by new bests, the
//! revive fights' cap at 50, the within-turn guard at 15 plays and the caps scored as deaths; its
//! scenario file is the recipe's (`mix_h1_a23heart_act4x10.jsonl`, whose Act-4 rows need the
//! final act).
//!
//! `--worlds K` (the `calls` part) makes K determinized roots of each env, env-major, and expands
//! every legal action of each, world by world (per env: world 0's actions, then world 1's, ...;
//! the trainer's search is env-major at the roots too, `np.repeat(envs, K)`, but option-major within
//! a root: a root's K worlds of one option, then the next option's), K worlds a root (the recipe's K
//! is 4): consecutive rows then share their env's state (its map, which the pool's encode caches per
//! worker thread) for about K times a root's legal actions in either order, so the cache's locality is
//! the trainer's. The default, 1, is the bench's rows of before.
//!
//! Run it with `--release` on the timing box (`cargo run --release -p sts-env --features
//! mimalloc --bin sts-poolbench -- ...`): the extension module `sts_env._native` is a release
//! build with mimalloc.

use std::alloc::{GlobalAlloc, Layout};
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::Instant;

use sts_env::buffers::RingStore;
use sts_env::config::EnvConfig;
use sts_env::game::EnvGame;
use sts_env::layout::ACTION_COUNT;
use sts_env::schema::DecisionKind;
use sts_env::seed::{SplitMix, splitmix64};
use sts_env::slot::EnvSlot;
use sts_env::sts::{Episode, Sampler, ScenarioPick, Scenarios, StsConfig, StsGame};
use sts_env::vec_env::VecEnvCore;

const USAGE: &str = "usage: sts-poolbench --scenarios FILE [--envs N] [--threads 1,16,96] \
                     [--warm S] [--seed S] [--reps R] [--chunks 0,8192,1024,64] \
                     [--parts sizes,leaf,calls] [--leaf-roots N] [--worlds K] \
                     [--config act|run]";

/// Counts allocations while `COUNT` is on (single-threaded parts only: the counters are shared
/// atomics, which would distort the threaded timings).
struct Counting;

static COUNT: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicI64 = AtomicI64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if COUNT.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            BYTES.fetch_add(l.size() as u64, Ordering::Relaxed);
            LIVE.fetch_add(l.size() as i64, Ordering::Relaxed);
        }
        unsafe { mimalloc::MiMalloc.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if COUNT.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            BYTES.fetch_add(l.size() as u64, Ordering::Relaxed);
            LIVE.fetch_add(l.size() as i64, Ordering::Relaxed);
        }
        unsafe { mimalloc::MiMalloc.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if COUNT.load(Ordering::Relaxed) {
            LIVE.fetch_sub(l.size() as i64, Ordering::Relaxed);
        }
        unsafe { mimalloc::MiMalloc.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if COUNT.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            BYTES.fetch_add(n as u64, Ordering::Relaxed);
            LIVE.fetch_add(n as i64 - l.size() as i64, Ordering::Relaxed);
        }
        unsafe { mimalloc::MiMalloc.realloc(p, l, n) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn counters() -> (u64, u64, i64) {
    (
        ALLOCS.load(Ordering::Relaxed),
        BYTES.load(Ordering::Relaxed),
        LIVE.load(Ordering::Relaxed),
    )
}

/// The process's minor faults and CPU time (user, system; seconds over all threads).
fn proc_stat() -> (u64, f64, f64) {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let Some(close) = s.rfind(')') else {
        return (0, 0.0, 0.0);
    };
    let f: Vec<&str> = s[close + 2..].split(' ').collect();
    // Fields after the comm: state is field 3 (index 0 here); minflt 10, utime 14, stime 15.
    let num = |i: usize| {
        f.get(i - 3)
            .and_then(|x| x.parse::<u64>().ok())
            .unwrap_or(0)
    };
    (num(10), num(14) as f64 / 100.0, num(15) as f64 / 100.0)
}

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

fn list(args: &[String], name: &str, default: &str) -> Vec<usize> {
    opt(args, name)
        .unwrap_or(default)
        .split(',')
        .map(|x| {
            x.parse()
                .unwrap_or_else(|_| panic!("{name}: bad list\n{USAGE}"))
        })
        .collect()
}

fn configs(path: &Path, kind: &str) -> (EnvConfig, StsConfig) {
    let content = StsConfig::parse_content("masked:implemented").unwrap();
    let scenarios = Scenarios::load(path, content.as_deref()).expect("the scenario file");
    if kind == "run" {
        let sts = StsConfig {
            sampler: Sampler::File {
                pick: ScenarioPick::Random,
            },
            scenarios: Some(scenarios),
            episode: Episode::Run,
            content,
            neow_fraction: 0.5,
            neow_ascension: vec![20, 20],
            final_act: Some(true),
            free_kill: true,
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
        return (env, sts);
    }
    assert_eq!(kind, "act", "--config: act or run\n{USAGE}");
    let sts = StsConfig {
        sampler: Sampler::File {
            pick: ScenarioPick::Random,
        },
        scenarios: Some(scenarios),
        episode: Episode::Act,
        content,
        neow_fraction: 0.15,
        neow_ascension: vec![0, 20],
        // The benchmark's act episodes as measured before the env's default (plain rows).
        final_act: Some(false),
        ..StsConfig::default()
    };
    sts.validate().expect("the config");
    let env = EnvConfig {
        stall_turns: 20,
        raise_on_illegal: false,
        ..EnvConfig::default()
    };
    (env, sts)
}

fn random_legal(mask: &[u8], rng: &mut SplitMix) -> i32 {
    let legal = mask.iter().filter(|&&b| b != 0).count() as u64;
    let mut k = rng.below(legal.max(1));
    for (a, &b) in mask.iter().enumerate() {
        if b != 0 {
            if k == 0 {
                return a as i32;
            }
            k -= 1;
        }
    }
    0
}

/// A core of `n` envs on `threads` threads, every env `warm` random legal steps in (the same
/// states for any thread count), and the ring slot holding their current observations.
fn warmed(
    n: usize,
    threads: usize,
    seed: u64,
    warm: usize,
    env_cfg: &EnvConfig,
    sts: &StsConfig,
) -> (VecEnvCore<StsGame>, RingStore, usize) {
    let mut core =
        VecEnvCore::new(n, Some(threads), seed, env_cfg.clone(), sts.clone()).expect("core");
    let mut ring = RingStore::new(2, n);
    core.reset(&mut ring.view(), 0).expect("reset");
    let mut rng = SplitMix(splitmix64(seed ^ 0x77));
    let mut acts = vec![0i32; n];
    for t in 0..warm {
        let s = t % 2;
        for (i, a) in acts.iter_mut().enumerate() {
            let k = s * n + i;
            *a = random_legal(
                &ring.obs.mask[k * ACTION_COUNT..(k + 1) * ACTION_COUNT],
                &mut rng,
            );
        }
        core.step(&acts, &mut ring.view(), 1 - s, None)
            .expect("step");
    }
    (core, ring, warm % 2)
}

/// Every legal (env, action) pair at ring slot `s`.
fn pairs(ring: &RingStore, s: usize, n: usize) -> Vec<(usize, i32)> {
    let mut v = Vec::new();
    for i in 0..n {
        let k = s * n + i;
        for (a, &b) in ring.obs.mask[k * ACTION_COUNT..(k + 1) * ACTION_COUNT]
            .iter()
            .enumerate()
        {
            if b != 0 {
                v.push((i, a as i32));
            }
        }
    }
    v
}

fn in_combat(slot: &EnvSlot<StsGame>) -> bool {
    matches!(
        slot.game.decision_kind(),
        DecisionKind::CombatTurn
            | DecisionKind::HandSelect
            | DecisionKind::GridSelect
            | DecisionKind::CardChoice
    )
}

/// Heap bytes and allocations of `f()` (a clone), counted.
fn heap<T>(f: impl FnOnce() -> T) -> (u64, u64) {
    let (a0, b0, _) = counters();
    COUNT.store(true, Ordering::Relaxed);
    let x = black_box(f());
    COUNT.store(false, Ordering::Relaxed);
    let (a1, b1, _) = counters();
    drop(x);
    (b1 - b0, a1 - a0)
}

#[derive(Default, Clone)]
struct Acc {
    n: u64,
    size: u64,
    bytes: u64,
    allocs: u64,
    max_bytes: u64,
}

fn part_sizes(core: &VecEnvCore<StsGame>, n: usize) {
    println!("\n== sizes ==");
    println!(
        "size_of: EnvSlot<StsGame> {} B, StsGame {} B, Game {} B",
        std::mem::size_of::<EnvSlot<StsGame>>(),
        std::mem::size_of::<StsGame>(),
        std::mem::size_of::<sts_engine::Game>()
    );
    // Per field of the engine game: (in combat, out of combat).
    let mut names: Vec<&'static str> = Vec::new();
    let mut acc: Vec<[Acc; 2]> = Vec::new();
    let mut add = |name: &'static str, ic: usize, size: usize, (b, a): (u64, u64)| {
        let i = match names.iter().position(|&x| x == name) {
            Some(i) => i,
            None => {
                names.push(name);
                acc.push(Default::default());
                names.len() - 1
            }
        };
        let x = &mut acc[i][ic];
        x.n += 1;
        x.size += size as u64;
        x.bytes += b;
        x.allocs += a;
        x.max_bytes = x.max_bytes.max(b);
    };
    for i in 0..n {
        let slot = core.env(i);
        let ic = if in_combat(slot) { 0 } else { 1 };
        let g = slot.game.game();
        macro_rules! field {
            ($($f:ident),* $(,)?) => {
                $(add(stringify!($f), ic, std::mem::size_of_val(&g.$f), heap(|| g.$f.clone()));)*
            };
        }
        field!(
            cfg,
            seed,
            rng,
            ids,
            passes,
            player,
            cards,
            powers,
            damage_arrays,
            mons,
            am,
            relic_statics,
            fx,
            room,
            ui,
            monster_list,
            elite_monster_list,
            boss_list,
            map,
            path_x,
            path_y,
            relic_pools,
            relics_to_remove_on_start,
            event_list,
            shrine_list,
            special_one_time_event_list,
            potion_pool,
            content_mask,
            trace,
            scratch,
            know,
            det,
        );
        add(
            "Game (whole)",
            ic,
            std::mem::size_of_val(g),
            heap(|| g.clone()),
        );
        let sg = &slot.game;
        add(
            "StsGame.spec",
            ic,
            std::mem::size_of_val(sg.spec()),
            heap(|| sg.spec().clone()),
        );
        add(
            "StsGame.inputs",
            ic,
            std::mem::size_of_val(sg.inputs()),
            heap(|| sg.inputs().to_vec()),
        );
    }
    println!(
        "{:<28} {:>8} | {:>10} {:>8} {:>10} | {:>10} {:>8} {:>10}",
        "field (clone)", "size_of", "heap B ic", "allocs", "max B", "heap B ooc", "allocs", "max B"
    );
    for (name, a) in names.iter().zip(&acc) {
        let m = |x: &Acc, v: u64| if x.n == 0 { 0.0 } else { v as f64 / x.n as f64 };
        println!(
            "{:<28} {:>8.0} | {:>10.0} {:>8.1} {:>10} | {:>10.0} {:>8.1} {:>10}",
            name,
            m(&a[0], a[0].size).max(m(&a[1], a[1].size)),
            m(&a[0], a[0].bytes),
            m(&a[0], a[0].allocs),
            a[0].max_bytes,
            m(&a[1], a[1].bytes),
            m(&a[1], a[1].allocs),
            a[1].max_bytes
        );
    }
    println!(
        "states: {} in combat, {} out of combat",
        acc[0][0].n, acc[0][1].n
    );
}

/// The live heap of the pool's slots, per slot, after the roots and after one expansion.
fn part_live(core: &mut VecEnvCore<StsGame>, ring: &RingStore, s: usize, n: usize) {
    let envs: Vec<usize> = (0..n).collect();
    let seeds: Vec<u64> = (0..n as u64).map(splitmix64).collect();
    core.pool_clear();
    COUNT.store(true, Ordering::Relaxed);
    let (_, _, l0) = counters();
    let (range, failed) = core.pool_roots(&envs, Some(&seeds)).expect("roots");
    let (_, _, l1) = counters();
    let pr: Vec<(usize, i32)> = pairs(ring, s, n)
        .into_iter()
        .filter(|(i, _)| !failed.contains(i))
        .collect();
    let parents: Vec<u32> = pr.iter().map(|&(i, _)| range.start + i as u32).collect();
    let actions: Vec<i32> = pr.iter().map(|&(_, a)| a).collect();
    let mut out = RingStore::new(1, parents.len());
    let (_, _, l2) = counters();
    core.pool_expand(&parents, &actions, out.view().slot(0, None).0)
        .expect("expand");
    let (_, _, l3) = counters();
    COUNT.store(false, Ordering::Relaxed);
    println!(
        "live heap per pool slot: roots {:.0} B ({} slots), children {:.0} B ({} slots; the \
         output block excluded)",
        (l1 - l0) as f64 / n as f64,
        n,
        (l3 - l2) as f64 / parents.len() as f64,
        parents.len()
    );
    core.pool_clear();
}

#[derive(Default)]
struct LeafAcc {
    leaves: u64,
    copy_ns: u128,
    step_ns: u128,
    encode_ns: u128,
    derive_ns: u128,
    zero_ns: u128,
    copy_allocs: u64,
    step_allocs: u64,
    hot_copy_ns: u128,
    steps: Vec<f64>,
}

fn part_leaf(core: &VecEnvCore<StsGame>, ring: &RingStore, s: usize, roots: usize, seed: u64) {
    println!("\n== leaf (one thread) ==");
    let cfg = core.cfg.clone();
    let game_cfg = core.game_config().clone();
    let n = core.num_envs();
    // Cold children: a ring of slots larger than the caches, each filled once first. Built as
    // the search pool builds its slots (`mark_pool_slot`: the `paths` records per thread).
    let pool_slot = |id: u64| {
        let mut s = EnvSlot::<StsGame>::new(id, seed, &game_cfg);
        s.game.mark_pool_slot();
        s
    };
    let m = 8192usize;
    let mut kids: Vec<Box<EnvSlot<StsGame>>> = (0..m)
        .map(|i| Box::new(pool_slot(1 << 41 | i as u64)))
        .collect();
    let mut out = RingStore::new(1, 1);
    let mut view = out.view();
    let (mut blk, _) = view.slot(0, None);
    let mut row = blk.row(0);
    let mut hot = Box::new(pool_slot(1 << 42));
    let mut acc: [LeafAcc; 2] = Default::default();
    let mut next = 0usize;
    let step = (n / roots.max(1)).max(1);
    // Fill every child once (warm capacities), then measure.
    for pass in 0..2 {
        for i in (0..n).step_by(step) {
            let env = core.env(i);
            let ic = if in_combat(env) { 0 } else { 1 };
            let mut root = pool_slot(1 << 43);
            root.copy_episode_from(env);
            if root.determinize(splitmix64(i as u64)).is_err() {
                continue;
            }
            let k = s * n + i;
            let mask = &ring.obs.mask[k * ACTION_COUNT..(k + 1) * ACTION_COUNT];
            for (a, &b) in mask.iter().enumerate() {
                if b == 0 {
                    continue;
                }
                let kid = &mut kids[next % m];
                next += 1;
                if pass == 0 {
                    kid.copy_episode_from(&root);
                    kid.step_leaf(a as i32, &mut row, &cfg);
                    continue;
                }
                let x = &mut acc[ic];
                let (a0, _, _) = counters();
                COUNT.store(true, Ordering::Relaxed);
                let t0 = Instant::now();
                kid.copy_episode_from(&root);
                let tc = Instant::now();
                COUNT.store(false, Ordering::Relaxed);
                let (a1, _, _) = counters();
                COUNT.store(true, Ordering::Relaxed);
                let t1 = Instant::now();
                kid.step_leaf(a as i32, &mut row, &cfg);
                let t2 = Instant::now();
                COUNT.store(false, Ordering::Relaxed);
                let (a2, _, _) = counters();
                let te = Instant::now();
                kid.encode(&mut row.obs, &cfg);
                let t3 = Instant::now();
                // The derived tables again (schema 1.23: `encode` wrote them once already).
                sts_env::derive::write(&mut row.obs);
                black_box(&row.obs.hashes[0]);
                let td = Instant::now();
                row.obs.zero();
                black_box(&row.obs.scalars[0]);
                let t4 = Instant::now();
                hot.copy_episode_from(&root);
                let t5 = Instant::now();
                x.leaves += 1;
                x.copy_ns += (tc - t0).as_nanos();
                x.step_ns += (t2 - t1).as_nanos();
                x.encode_ns += (t3 - te).as_nanos();
                x.derive_ns += (td - t3).as_nanos();
                x.zero_ns += (t4 - td).as_nanos();
                x.hot_copy_ns += (t5 - t4).as_nanos();
                x.copy_allocs += a1 - a0;
                x.step_allocs += a2 - a1;
                x.steps.push((t2 - t1).as_nanos() as f64 / 1e3);
            }
        }
    }
    for (name, x) in ["in combat", "out of combat"].iter().zip(&mut acc) {
        if x.leaves == 0 {
            continue;
        }
        x.steps.sort_by(|a, b| a.total_cmp(b));
        let q = |p: f64| x.steps[((x.steps.len() - 1) as f64 * p) as usize];
        println!(
            "{name}: step_leaf us p50 {:.1} p90 {:.1} p99 {:.1} max {:.1}; {:.2} allocations per step",
            q(0.5),
            q(0.9),
            q(0.99),
            q(1.0),
            x.step_allocs as f64 / x.leaves as f64
        );
        let us = |v: u128| v as f64 / x.leaves as f64 / 1e3;
        println!(
            "{name}: {} leaves; per leaf (us): copy {:.2} (warm slot {:.2}; {:.1} allocations), \
             step+encode {:.2}, of which encode {:.2} (its derive {:.2}; zero {:.2}); total {:.2}",
            x.leaves,
            us(x.copy_ns),
            us(x.hot_copy_ns),
            x.copy_allocs as f64 / x.leaves as f64,
            us(x.step_ns),
            us(x.encode_ns),
            us(x.derive_ns),
            us(x.zero_ns),
            us(x.copy_ns + x.step_ns)
        );
    }
}

struct Timed {
    wall: f64,
    user: f64,
    sys: f64,
    minflt: u64,
}

fn timed(f: impl FnOnce()) -> Timed {
    let (f0, u0, s0) = proc_stat();
    let t = Instant::now();
    f();
    let wall = t.elapsed().as_secs_f64();
    let (f1, u1, s1) = proc_stat();
    Timed {
        wall,
        user: u1 - u0,
        sys: s1 - s0,
        minflt: f1 - f0,
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

#[allow(clippy::too_many_arguments)]
fn part_calls(
    n: usize,
    threads: usize,
    seed: u64,
    warm: usize,
    reps: usize,
    chunks: &[usize],
    worlds: usize,
    env_cfg: &EnvConfig,
    sts: &StsConfig,
) {
    let (mut core, ring, s) = warmed(n, threads, seed, warm, env_cfg, sts);
    // `worlds` roots per env, env-major (the trainer's `np.repeat(envs, K)`), and every legal
    // action of every root, root by root: consecutive rows share their env's state as the
    // search's do (its lines in cohort order, a root's K worlds and their options together).
    let envs: Vec<usize> = (0..n)
        .flat_map(|i| std::iter::repeat_n(i, worlds))
        .collect();
    let env_pairs = pairs(&ring, s, n);
    let mut pr: Vec<(usize, i32)> = Vec::with_capacity(env_pairs.len() * worlds);
    let mut lo = 0;
    while lo < env_pairs.len() {
        let i = env_pairs[lo].0;
        let hi = lo + env_pairs[lo..].iter().take_while(|p| p.0 == i).count();
        for w in 0..worlds {
            pr.extend(env_pairs[lo..hi].iter().map(|&(_, a)| (i * worlds + w, a)));
        }
        lo = hi;
    }
    println!(
        "\n== calls: {threads} threads, {n} envs x {worlds} worlds, {} (root, action) pairs ==",
        pr.len()
    );
    let report = |what: &str, rows: usize, calls: usize, ts: &[Timed]| {
        let wall = median(ts.iter().map(|t| t.wall).collect());
        let cpu: f64 = ts.iter().map(|t| t.user + t.sys).sum::<f64>() / ts.len() as f64;
        let sys: f64 = ts.iter().map(|t| t.sys).sum::<f64>() / ts.len() as f64;
        let flt: f64 = ts.iter().map(|t| t.minflt as f64).sum::<f64>() / ts.len() as f64;
        println!(
            "{what:<34} {rows:>7} rows {calls:>4} calls: {:>8.2} ms, {:>7.0} ns/row; cpu {:>6.2} \
             us/row (sys {:>4.0}%); faults {:>6.2}/row",
            wall * 1e3,
            wall * 1e9 / rows as f64,
            cpu * 1e6 / rows as f64,
            if cpu > 0.0 { sys / cpu * 100.0 } else { 0.0 },
            flt / rows as f64
        );
    };
    let mut seeds: Vec<u64> = (0..envs.len() as u64)
        .map(|i| splitmix64(seed ^ i))
        .collect();
    // Output blocks allocated once and reused (the trainer's pinned blocks are).
    let mut out = RingStore::new(1, pr.len());
    let mut o2 = RingStore::new(1, pr.len());
    for &chunk in chunks {
        let mut roots_t = Vec::new();
        let mut expand_t = Vec::new();
        let mut step_t = Vec::new();
        let mut encode_t = Vec::new();
        let mut check_t = Vec::new();
        let (mut rows, mut calls, mut step_rows, mut encode_rows) = (0, 0, 0, 0);
        for rep in 0..reps + 1 {
            core.pool_clear();
            for x in &mut seeds {
                *x = splitmix64(*x);
            }
            let mut res = None;
            let t = timed(|| res = Some(core.pool_roots(&envs, Some(&seeds)).expect("roots")));
            let (range, failed) = res.unwrap();
            let p: Vec<(usize, i32)> = pr
                .iter()
                .copied()
                .filter(|(i, _)| !failed.contains(i))
                .collect();
            let parents: Vec<u32> = p.iter().map(|&(i, _)| range.start + i as u32).collect();
            let actions: Vec<i32> = p.iter().map(|&(_, a)| a).collect();
            let k = parents.len();
            let c = if chunk == 0 { k } else { chunk.min(k) };
            // The batch check's sequential share: every parent's slot looked up and read.
            let t0 = Instant::now();
            let mut legal = 0u64;
            for (j, &id) in parents.iter().enumerate() {
                let sl = core.pool_slot(id).expect("slot");
                legal += (sl.broken.is_none() && sl.is_started() && sl.is_legal(actions[j])) as u64;
            }
            black_box(legal);
            let check = t0.elapsed().as_secs_f64();
            let mut starts = Vec::new();
            let te = timed(|| {
                let mut v = out.view();
                let (mut blk, _) = v.slot(0, None);
                blk = blk.split_at(k).0;
                let mut lo = 0;
                while lo < k {
                    let hi = (lo + c).min(k);
                    let (head, tail) = blk.split_at(hi - lo);
                    let r = core
                        .pool_expand(&parents[lo..hi], &actions[lo..hi], head)
                        .expect("expand");
                    starts.push(r);
                    blk = tail;
                    lo = hi;
                }
            });
            // A playout step of the live children (one call per expansion chunk, as the
            // trainer's), the batches prepared before the clock starts.
            let mut rng = SplitMix(splitmix64(rep as u64));
            let mut batches = Vec::new();
            let mut base = 0usize;
            for r in &starts {
                let (mut ids, mut acts) = (Vec::new(), Vec::new());
                for j in 0..r.len() {
                    let q = base + j;
                    if out.terminated[q] != 0 || out.truncated[q] != 0 || out.error_code[q] != 0 {
                        continue;
                    }
                    ids.push(r.start + j as u32);
                    acts.push(random_legal(
                        &out.obs.mask[q * ACTION_COUNT..(q + 1) * ACTION_COUNT],
                        &mut rng,
                    ));
                }
                base += r.len();
                if !ids.is_empty() {
                    batches.push((ids, acts));
                }
            }
            let srows: usize = batches.iter().map(|(ids, _)| ids.len()).sum();
            let ts = timed(|| {
                let mut v = o2.view();
                let (mut blk, _) = v.slot(0, None);
                for (ids, acts) in &batches {
                    let (head, tail) = blk.split_at(ids.len());
                    core.pool_step(ids, acts, head).expect("step");
                    blk = tail;
                }
            });
            // The encode alone: the live slots stepped again with an illegal action each (the
            // env's ILLEGAL_ACTION path: the ring fields cleared and the observation written; the
            // slot does not move), one call per playout batch.
            let mut enc_batches = Vec::new();
            let mut base = 0usize;
            for (ids, _) in &batches {
                let (mut eids, mut eacts) = (Vec::new(), Vec::new());
                for (j, &id) in ids.iter().enumerate() {
                    let q = base + j;
                    if o2.terminated[q] != 0 || o2.truncated[q] != 0 || o2.error_code[q] != 0 {
                        continue;
                    }
                    let m = &o2.obs.mask[q * ACTION_COUNT..(q + 1) * ACTION_COUNT];
                    eids.push(id);
                    eacts.push(m.iter().position(|&b| b == 0).expect("an illegal action") as i32);
                }
                base += ids.len();
                if !eids.is_empty() {
                    enc_batches.push((eids, eacts));
                }
            }
            let erows: usize = enc_batches.iter().map(|(ids, _)| ids.len()).sum();
            let tn = timed(|| {
                let mut v = out.view();
                let (mut blk, _) = v.slot(0, None);
                for (ids, acts) in &enc_batches {
                    let (head, tail) = blk.split_at(ids.len());
                    core.pool_step(ids, acts, head).expect("encode");
                    blk = tail;
                }
            });
            if rep > 0 {
                roots_t.push(t);
                expand_t.push(te);
                step_t.push(ts);
                encode_t.push(tn);
                check_t.push(check);
            }
            rows = k;
            calls = k.div_ceil(c);
            step_rows = srows;
            encode_rows = erows;
        }
        if chunk == chunks[0] {
            report("pool_roots (determinize)", envs.len(), 1, &roots_t);
        }
        report(
            &format!("pool_expand chunk {chunk}"),
            rows,
            calls,
            &expand_t,
        );
        report(
            &format!("pool_step chunk {chunk}"),
            step_rows,
            calls,
            &step_t,
        );
        report(
            &format!("pool_step illegal (encode) {chunk}"),
            encode_rows,
            calls,
            &encode_t,
        );
        println!(
            "{:<34} {rows:>7} rows: {:>8.2} ms sequential",
            "  batch check (lookups)",
            median(check_t) * 1e3
        );
    }
    println!("engine errors: {}", core.engine_errors());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return;
    }
    let path = PathBuf::from(opt(&args, "--scenarios").expect(USAGE));
    let n: usize = num(&args, "--envs", 4096);
    let warm: usize = num(&args, "--warm", 8);
    let seed: u64 = num(&args, "--seed", 1);
    let reps: usize = num(&args, "--reps", 5);
    let leaf_roots: usize = num(&args, "--leaf-roots", 512);
    let worlds: usize = num(&args, "--worlds", 1);
    let threads = list(&args, "--threads", "1,16,96");
    let chunks = list(&args, "--chunks", "0,8192,1024,64");
    let parts: Vec<String> = opt(&args, "--parts")
        .unwrap_or("sizes,leaf,calls")
        .split(',')
        .map(str::to_string)
        .collect();
    let (env_cfg, sts) = configs(&path, opt(&args, "--config").unwrap_or("act"));
    let t = Instant::now();
    if parts.iter().any(|p| p == "sizes" || p == "leaf") {
        let (mut core, ring, s) = warmed(n, threads[threads.len() - 1], seed, warm, &env_cfg, &sts);
        println!(
            "warmed {n} envs {warm} steps in {:.1} s",
            t.elapsed().as_secs_f64()
        );
        if parts.iter().any(|p| p == "sizes") {
            part_sizes(&core, n);
            part_live(&mut core, &ring, s, n);
        }
        if parts.iter().any(|p| p == "leaf") {
            part_leaf(&core, &ring, s, leaf_roots, seed);
        }
    }
    if parts.iter().any(|p| p == "calls") {
        for &th in &threads {
            part_calls(n, th, seed, warm, reps, &chunks, worlds, &env_cfg, &sts);
        }
    }
}
