//! Java: (none) — **not Java state**: the probability distribution of a monster's move as the
//! player can know it (stage 1 of the Runic Dome chapter,
//! docs/research/2026-12-11-runic-dome-intent-tokens-handoff.md; notes/design.md "Monster move
//! distributions"). A monster's script is public information (notes/design.md, the user,
//! 2026-11-30); its rolls are not. Game logic never reads anything here, nothing here is dumped
//! (the canonical state and its hash do not see it), and a game's play is the same with or
//! without it.
//!
//! # What it computes
//! - **`P(now)`** ([`now`]): the distribution of the move the monster holds, as the player knows
//!   it. Without Runic Dome the move is on screen: one-hot on `move_`, derived when asked (a game
//!   without Dome stores nothing and pays a flag test a roll). Under Dome it is the monster's
//!   [`Belief`], fixed when the move was set and never recomputed from a state that has moved on.
//! - **`P(next)`** ([`next`]): the distribution of the move after it, `sum over a of P(now = a) x
//!   P(next | now = a)`, each conditional the class's own code run on the monster as if `a` had
//!   been set and then executed ([`MonsterClass::script_after`]), with everything else (HP, the
//!   other monsters, the player) read as it stands when asked. Computed on demand; a move with
//!   no successor (an escape, a split's death) gives no mass, so the total can be below 1.
//! - **The number a move would display** is `abstract_monster::displayed_damage`, the body of
//!   `calculateDamage` without the write.
//!
//! # The probe: the scripts' own code, enumerated
//! No table restates a script. While a probe is on ([`Probe::on`]) an `aiRng` draw (`random`,
//! `random_range`, `random_boolean`, `random_boolean_chance`: all the scripts use) returns a
//! scripted outcome and multiplies the path's weight instead of touching a stream; [`paths`] runs
//! the script once per path, depth-first over the choice points it meets, and restores the
//! monster after each. The weights are the generator's exact odds: `random(n)` is `n + 1` equal
//! outcomes (`nextInt`'s rejection loop is uniform), `random_boolean()` two halves,
//! `random_boolean_chance(p)` is true with `ceil(p * 2^24) / 2^24` (`nextFloat()` is one of the
//! 2^24 floats `k * 2^-24`, compared `< p`). Nothing is rounded but the last bits of an `f64`
//! sum; the only assumption is that xorshift128+'s outputs are uniform.
//!
//! **A probe draw is not a draw.** It returns before the draw functions' guard: no stream
//! advances, no world mark (`crate::world`), no free-kill hidden-read note, no trace record,
//! and no coverage count (`cov!`, `cov_leaf!`). A draw of another stream or by another method
//! under a probe panics (`draw::guard`), in every build: it would move a real stream.
//!
//! **A roll** (`rollMove()`: `getMove(aiRng.random(99))`) is enumerated by [`roll_into`]: all
//! 100 values, each with its inner draws. **A reroll** (`this.getMove(aiRng.random(a, b))`
//! inside `getMove`: Writhing Mass, Gremlin Leader, Darkling, Reptomancer, Time Eater, Shelled
//! Parasite) is one probe operation, `abstract_monster::get_move_random[_range]`: its path ends
//! with "the roll again, uniform on `a..=b`". The scripts' rerolls form cycles (Writhing Mass:
//! 20-39 after an ATTACK_DEBUFF rerolls on 0-19, whose 10-19 can reroll on 20-99), so a plain
//! tree walk would not end; `roll_into` solves the linear system of the mass entering each
//! reroll range instead (at most [`MAX_RANGES`] unknowns) and runs the values a reroll can reach
//! a second time with that mass. **A class that rerolls must use the helper** (all six do; a
//! test scans for a recursive `get_move`): with a bare draw followed by a recursion the probe
//! would walk every value of every reroll and, on a cycle, stop at its bounds ([`PROBE_DEPTH`]
//! choice points, [`MAX_PATHS`] paths a run) with [`MoveDist::inexact`] set.
//!
//! **Leaving the game untouched.** A script runs in place on its own monster. [`paths`] saves
//! what a script may write ([`Saved`]: the AI fields, `move_`, the intent's copies that
//! `createIntent` writes, the history's length) and restores it after every path; the probe's
//! own state is [`Game::probe`], back at [`Probe::IDLE`] when the outermost enumeration ends.
//! Nothing allocates: the accumulators live on the stack. `tests/it/move_dist.rs` compares the
//! whole game (its `Debug` text: every stream, every monster, the queue) before and after every
//! call, and counts allocations.
//!
//! # `P(now)` under Dome: the recording rules
//! The beliefs live beside the monsters ([`MonsterGroup::beliefs`], one per monster that set a
//! move under Dome; empty in a game without Dome, so a clone carries nothing). A group records
//! them when it was built under Dome ([`MonsterGroup::hidden`], read once on the reset path:
//! the hooks of a game without Dome are one flag test each). Every move is set through
//! `abstract_monster::set_move`, and every set is one of:
//! 1. **A roll** (`abstract_monster::roll_move`: the spawn's `init()`, a `RollMoveAction`).
//!    [`before_roll`] runs the probe on the monster before the real roll and stores the result;
//!    the real roll's own `set_move` then changes nothing ([`Probe::rolling`]).
//!    **If the move it replaces was never executed** (a reroll before the monster's turn: Writhing
//!    Mass's Reactive when hit, a split's roll behind a thorns hit), the script reads a history
//!    whose last entry the player never saw: the new belief is the mixture, for each move `a` of
//!    the old belief, of the roll's distribution on the monster as if `a` were the last set move
//!    ([`as_if`]), weighted by `P(a)`.
//! 2. **The turn's own set** (a `takeTurn` that sets the next move itself, at once or by a
//!    `SetMoveAction`, instead of queueing a `RollMoveAction`: Looter, The Guardian, the
//!    gremlins). At the dispatcher (`monsters::take_turn`, where the executed move becomes
//!    public) [`before_turn`] enumerates the class's [`MonsterClass::script_after`] for the
//!    executed move; if no path of it rolls, that distribution is the belief and the next
//!    `set_move` of the monster leaves it as it is ([`Belief::turn_set`]). A draw inside
//!    `takeTurn` (Looter's smoke bomb or lunge) is thus the hook's draw, enumerated like any
//!    other.
//! 3. **Any other set** (a `changeState`, `damage` or `die` override, a pre-battle action, a
//!    constructor): a deterministic trigger the player sees (the Guardian's mode shift, a
//!    slime's split at half HP, Lagavulin waking). One-hot on the move set.
//!
//! Between two sets the belief moves only when the player learns something of the move it is
//! about: a card that reads the intent and shows the result ([`learned`]: Bayes' rule on the
//! outcomes that agree with what was shown).
//!
//! Limits, stated: (a) the mixture replaces the last history entry only, so a class that both
//! rerolls before executing and reads below the last entry (`lastMoveBefore`, `lastTwoMoves`)
//! would read a move the player never saw (none of the worked classes; T3's test would show
//! it); (b) rule 2 takes the first `set_move` after the dispatch for the turn's own, so a class
//! with a drawn turn set and a trigger that can fire in between needs its own care (none of the
//! worked classes); (c) a `script_after` whose paths mix a direct set with a roll is read as a
//! roll; (d) a game that did not see its move set under Dome has no belief, and [`now`] then
//! answers one-hot on the true move and says so ([`NowSource::Unrecorded`]): a state read by
//! `canonical::load` (each monster that holds a move stays unrecorded, whatever rolls or sets
//! replace that move, until it executes one: [`after_load`]; a monster spawned later is
//! recorded from its first roll; a state at a fight's door has its beliefs made again:
//! [`first_moves`]), and a relic handed over in the middle of a fight (nothing is
//! recorded until the next group is built).
//!
//! # The monster as if another move had been set
//! An outcome keeps the AI fields its script left ([`MoveOutcome::ai`]). [`as_if`] puts the
//! monster in the state "the script chose `a`": `move_`, the history's last entry, and the AI
//! fields: its present ones when the true move's outcome and `a`'s left the same fields (most
//! audited classes: their scripts write the same on every path), else `a`'s, as the roll left
//! them. In that second case a field that moved since the roll for another reason goes back to
//! its value at the roll: an auditor of a class whose `get_move` writes by path (Champ's
//! `forgeTimes`) checks that nothing else writes its fields between a roll and the monster's
//! turn without setting a move (a per-field merge would need `java_fields!` to write it). It
//! assumes every path to one move leaves the same fields. [`MoveDist::ai_conflict`] says when
//! not (the probabilities are still right; the tests assert it never happens in a roll of an
//! audited class), and a distribution computed from such a belief (the mixture of a reroll,
//! `P(next)`) is [`MoveDist::inexact`]: its conditionals ran from the fields the source kept.
//! The City's three that write by path were checked so (stage 1b): Champ (`forgeTimes` with
//! DEFENSIVE_STANCE), Book of Stabbing (`stabCount` with STAB, below A18) and Bronze Orb
//! (`usedStasis` with STASIS); nothing else writes their fields between a roll and the turn.
//!
//! # Auditing a class
//! A class is **audited** ([`MonsterClass::MOVE_DIST_AUDITED`]) when someone has read its
//! `get_move`, every other place that sets its move and its `take_turn`, written what it needs,
//! and its tests pass (`tests/it/move_dist.rs` runs every audited class that has a fight in its
//! table: add the class's encounter there). The recipe, per class:
//! 1. **List the sets.** `grep -n 'set_move\|SetMoveAction\|RollMoveAction\|roll_move' FILE`,
//!    and the powers and actions that name the class. Sort each into roll, turn's own set, or
//!    trigger (the three rules above).
//! 2. **`get_move`:** it must write only its own monster (AI fields, through `set_move`, through
//!    `create_intent`) and draw only by the four `aiRng` methods; anything else it does to the
//!    game goes behind `if !g.probe.on` (Champ queues a Talk before its EXECUTE). The tests run
//!    this for **every** class, audited or not (the probe runs every class's `get_move` under
//!    Dome): the whole game compared around a probe, and a fight under Dome played with and
//!    without the recording. A reroll becomes
//!    `abstract_monster::get_move_random(g, m, range, site)` or `get_move_random_range(g, m,
//!    start, end, site)` (the same draw, the same trace record, then the dispatcher's
//!    `get_move`); nothing may be written before it in that call (the probe checks and sets
//!    `inexact`).
//! 3. **`take_turn` -> [`MonsterClass::script_after`].** The default is "nothing changes, then a
//!    roll". Override it when `take_turn(a)`:
//!    - **changes an AI field the script reads** (a counter, a flag: Lagavulin's
//!      `debuffTurnCount`, Writhing Mass's `usedMegaDebuff`): make the same change, then
//!      [`then_roll`];
//!    - **sets the next move itself** (a fixed cycle, a `SetMoveAction`): set it with the same
//!      `set_move` arguments and do not roll; with its own draw (Looter), draw with the same
//!      `rng!` call;
//!    - **does both** (Lagavulin's IDLE sets IDLE and queues a roll): both, in the game's order;
//!    - **has no successor** (ESCAPE, SPLIT, an explosion; the turn after which a power on
//!      screen ends the monster: Explosive or Fading at 1): return without a set or a roll;
//!    - **changes what the script reads outside the monster's AI fields** (Gremlin Leader's
//!      Rally adds two gremlins before its roll; the Healer's Heal heals the room before its
//!      own; Reptomancer's spawn adds daggers, and a dagger listed before it explodes before
//!      its turn; a Darkling's REINCARNATE clears `halfDead`): pass the difference through
//!      [`set_hint`] and read it in `get_move` with [`hint`] (0 in every real call). The hint
//!      is one number whose meaning is the class's own.
//!
//!    The hook runs only under a probe: it queues nothing, creates nothing, and writes only its
//!    own monster.
//! 4. **Triggers** (`change_state`, `damage`, `die`, pre-battle): nothing to write when the
//!    trigger is public and deterministic (rule 3 makes it one-hot). One that draws, or that
//!    the player cannot see, needs a decision: stop and ask. **A half-dead monster is live**
//!    for [`now`] and [`next`] (the game still draws its intent and it takes its turn): the
//!    hit that brings a Darkling or the Awakened One to 0 HP sets COUNT or REBIRTH in `damage`
//!    (one-hot), and the moves behind them come from the roll as for any monster.
//! 5. **Hidden inputs:** list every field the scripts read that a player may not have seen yet
//!    (a damage number rolled at construction, a private flag) with the moment it becomes
//!    public: the observation stage decides what to show.
//! 6. Set `MOVE_DIST_AUDITED`, add the fight to the tests' table, run `cargo test --profile opt
//!    -p sts-engine --test it move_dist::`. **Every ported class is audited**
//!    (`every_ported_class_is_audited` there fails for a ported class without the flag or
//!    without a fight, so a class ported later comes here first); the moves of a class's list
//!    are met a mode at a time (with Runic Dome and without), by T4's play or by a driven test.

use crate::characters::abstract_player::has_relic;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::RelicId;
use crate::monsters::{self, EnemyMoveInfo, MonRef, MonsterAi};
use crate::rng::Stream;

#[cfg(doc)]
use crate::monsters::{MonsterClass, MonsterGroup};

/// The outcomes a [`MoveDist`] holds. The largest roll of the worked classes has 5 (Writhing
/// Mass); a roll past it sets [`MoveDist::inexact`], which the tests refuse.
pub const MOVE_DIST_CAP: usize = 8;

/// The choice points one path of a script may meet (the worked classes: 2).
pub const PROBE_DEPTH: usize = 8;

/// The distinct reroll ranges one roll may meet (Writhing Mass: 5).
pub const MAX_RANGES: usize = 8;

/// The reroll transitions one roll may record: (value, range) pairs.
const MAX_TRANS: usize = 256;

/// The paths one run of a script may have (the worked classes: 3).
const MAX_PATHS: u32 = 4096;

/// One outcome of a distribution: the move the script set, its probability, and the monster's
/// AI fields after the script chose it (module docs, "The monster as if").
#[derive(Clone, Debug, PartialEq)]
pub struct MoveOutcome {
    pub mv: EnemyMoveInfo,
    pub p: f64,
    pub ai: MonsterAi,
}

/// A distribution over a monster's moves: at most [`MOVE_DIST_CAP`] outcomes, merged by the
/// `EnemyMoveInfo` the script set (byte, intent, base damage, multiplier, multi flag), in the
/// order the enumeration met them. The probabilities need not sum to 1 (module docs).
#[derive(Clone, Debug, PartialEq)]
pub struct MoveDist {
    out: [Option<MoveOutcome>; MOVE_DIST_CAP],
    n: u8,
    /// A bound was hit (outcomes, path depth, reroll ranges or transitions), a reroll loop
    /// never ends, a script did what the probe does not model, or the distribution was computed
    /// from one that is inexact or in [`MoveDist::ai_conflict`] (a mixture over a belief: its
    /// conditionals ran from the fields the source kept): the probabilities are not exact.
    /// Never set for an audited class (the tests).
    pub inexact: bool,
    /// Two paths to one move left different AI fields (the first is kept): the probabilities
    /// are right, an outcome's `ai` may not be. A distribution computed from this one is
    /// `inexact`.
    pub ai_conflict: bool,
}

impl Default for MoveDist {
    fn default() -> Self {
        Self::new()
    }
}

impl MoveDist {
    pub const fn new() -> MoveDist {
        MoveDist {
            out: [const { None }; MOVE_DIST_CAP],
            n: 0,
            inexact: false,
            ai_conflict: false,
        }
    }

    /// The certain move `mv`.
    pub fn one_hot(mv: EnemyMoveInfo, ai: &MonsterAi) -> MoveDist {
        let mut d = MoveDist::new();
        d.add(mv, 1.0, ai);
        d
    }

    pub fn clear(&mut self) {
        for o in &mut self.out[..self.n as usize] {
            *o = None;
        }
        self.n = 0;
        self.inexact = false;
        self.ai_conflict = false;
    }

    pub fn len(&self) -> usize {
        self.n as usize
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// The outcomes, in the order they were met.
    pub fn iter(&self) -> impl Iterator<Item = &MoveOutcome> {
        self.out[..self.n as usize].iter().flatten()
    }

    /// The outcomes, to change in place what every outcome of one move holds alike (the
    /// determinizer's redraw of a base damage rolled at construction,
    /// `crate::determinize::set_rolled`: the outcomes stay distinct moves).
    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut MoveOutcome> {
        self.out[..self.n as usize].iter_mut().flatten()
    }

    /// The outcome that sets exactly `mv`.
    pub fn find(&self, mv: &EnemyMoveInfo) -> Option<&MoveOutcome> {
        self.iter().find(|o| o.mv == *mv)
    }

    /// The probability of move byte `b` (summed over the outcomes that set it).
    pub fn p_byte(&self, b: i8) -> f64 {
        self.iter()
            .filter(|o| o.mv.next_move == b)
            .map(|o| o.p)
            .sum()
    }

    /// The total probability.
    pub fn total(&self) -> f64 {
        self.iter().map(|o| o.p).sum()
    }

    /// Adds `p` to the outcome `mv` (a new outcome keeps `ai`).
    pub fn add(&mut self, mv: EnemyMoveInfo, p: f64, ai: &MonsterAi) {
        for o in self.out[..self.n as usize].iter_mut().flatten() {
            if o.mv == mv {
                o.p += p;
                if o.ai != *ai {
                    self.ai_conflict = true;
                }
                return;
            }
        }
        if (self.n as usize) < MOVE_DIST_CAP {
            self.out[self.n as usize] = Some(MoveOutcome {
                mv,
                p,
                ai: ai.clone(),
            });
            self.n += 1;
        } else {
            self.inexact = true;
        }
    }
}

/// How a path of a script ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// Still running, or returned: a set if `sets > 0`, else nothing (no successor).
    Open,
    /// [`then_roll`]: the move is the roll's, on the monster as the script left it.
    Roll,
    /// [`probe_reroll`]: the roll again, its value uniform on `lo..=hi`.
    Reroll { lo: i32, hi: i32 },
}

/// The probe's state while a script runs ([`Game::probe`]): the scripted choices of the path
/// being replayed and its weight. [`Probe::IDLE`] outside an enumeration (so two games that
/// differ only in a finished probe are equal), except `rolling`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
    /// A script is running hypothetically: `aiRng` draws are scripted, `set_move` records
    /// nothing, coverage counts nothing.
    pub on: bool,
    /// The real roll of a monster whose belief [`before_roll`] just fixed is running: its own
    /// `set_move` is not a trigger.
    pub rolling: bool,
    end: End,
    /// `set_move` calls of the running path.
    sets: u8,
    /// The next choice point's index in the running path.
    pos: u8,
    /// The choice points of the path being replayed: `choice[..len]`.
    len: u8,
    /// A path met more than [`PROBE_DEPTH`] choice points, or a draw of more than 255 outcomes.
    overflow: bool,
    choice: [u8; PROBE_DEPTH],
    arity: [u8; PROBE_DEPTH],
    weight: f64,
    /// A class's own hypothetical ([`set_hint`]).
    hint: i32,
}

impl Default for Probe {
    fn default() -> Self {
        Probe::IDLE
    }
}

impl Probe {
    pub const IDLE: Probe = Probe {
        on: false,
        rolling: false,
        end: End::Open,
        sets: 0,
        pos: 0,
        len: 0,
        overflow: false,
        choice: [0; PROBE_DEPTH],
        arity: [0; PROBE_DEPTH],
        weight: 1.0,
        hint: 0,
    };

    /// A `set_move` under the probe (`abstract_monster::set_move`).
    #[inline]
    pub(crate) fn note_set(&mut self) {
        self.sets = self.sets.saturating_add(1);
    }

    /// The outcome of the next choice point, of `arity` outcomes: the replayed one, or the
    /// first of a new point.
    fn choose(&mut self, arity: u32) -> u32 {
        let i = self.pos as usize;
        if i >= PROBE_DEPTH || arity > 255 {
            self.overflow = true;
            return 0;
        }
        if i >= self.len as usize {
            self.choice[i] = 0;
            self.arity[i] = arity as u8;
            self.len = i as u8 + 1;
        }
        debug_assert_eq!(
            self.arity[i] as u32, arity,
            "a script's draws differ between two runs of one path"
        );
        self.pos += 1;
        self.choice[i] as u32
    }

    /// Moves to the next path, depth-first; false when every path has run.
    fn advance(&mut self) -> bool {
        while self.len > 0 {
            let i = self.len as usize - 1;
            if self.choice[i] + 1 < self.arity[i] {
                self.choice[i] += 1;
                return true;
            }
            self.len -= 1;
        }
        false
    }

    fn begin_path(&mut self) {
        self.pos = 0;
        self.sets = 0;
        self.weight = 1.0;
        self.end = End::Open;
        self.hint = 0;
    }
}

/// `random(range)` / `random(start, end)` under a probe: `hi - lo + 1` equal outcomes.
#[cold]
pub(crate) fn probe_int(g: &mut Game, s: Stream, lo: i32, hi: i32) -> i32 {
    assert!(
        s == Stream::AiRng,
        "a script drew from {s:?} under a probe (crate::move_dist)"
    );
    let k = hi as i64 - lo as i64 + 1;
    if k <= 1 {
        return lo;
    }
    let c = g.probe.choose(k.min(u32::MAX as i64) as u32);
    g.probe.weight /= k as f64;
    lo.wrapping_add(c as i32)
}

/// `randomBoolean()` (`p_true` 0.5) / `randomBoolean(chance)` under a probe.
#[cold]
pub(crate) fn probe_bool(g: &mut Game, s: Stream, p_true: f64) -> bool {
    assert!(
        s == Stream::AiRng,
        "a script drew from {s:?} under a probe (crate::move_dist)"
    );
    if p_true >= 1.0 {
        return true;
    }
    if p_true <= 0.0 || p_true.is_nan() {
        return false;
    }
    let t = g.probe.choose(2) == 0;
    g.probe.weight *= if t { p_true } else { 1.0 - p_true };
    t
}

/// The probability that `randomBoolean(chance)` is true: `nextFloat() < chance` with
/// `nextFloat()` uniform on the 2^24 floats `k * 2^-24`.
pub fn chance_true(chance: f32) -> f64 {
    const N: i64 = 1 << 24;
    // The count of `k` in `0..2^24` with `k < chance * 2^24` (exact in `f64`): its ceiling,
    // kept inside `0..=2^24`. A NaN chance compares false with everything: never true.
    let x = chance as f64 * N as f64;
    let t = x as i64;
    let k = if (t as f64) < x { t + 1 } else { t };
    if k <= 0 {
        0.0
    } else if k >= N {
        1.0
    } else {
        k as f64 / N as f64
    }
}

/// In a [`MonsterClass::script_after`]: the monster's next move is rolled (`takeTurn` queued a
/// `RollMoveAction`), on the monster as the hook leaves it. The last thing the hook does.
pub fn then_roll(g: &mut Game, _m: MonRef) {
    debug_assert!(g.probe.on, "script_after runs only under a probe");
    g.probe.end = End::Roll;
}

/// A script's reroll under a probe (`abstract_monster::get_move_random[_range]`): the path
/// ends with the roll again, uniform on `lo..=hi`. `move_` gets a stand-in if the monster has
/// none, for a `createIntent` after the reroll (Writhing Mass); the path's restore undoes it.
#[cold]
pub(crate) fn probe_reroll(g: &mut Game, m: MonRef, lo: i32, hi: i32) {
    g.probe.end = End::Reroll { lo, hi };
    let mo = g.mons.get_mut(m);
    if mo.move_.is_none() {
        mo.move_ = Some(EnemyMoveInfo {
            next_move: -1,
            intent: Intent::Debug,
            base_damage: -1,
            multiplier: 0,
            is_multi_damage: false,
        });
    }
}

/// In a [`MonsterClass::script_after`]: a hypothetical outside the monster's own fields that the
/// class's `get_move` reads through [`hint`] (Gremlin Leader: the gremlins its Rally adds before
/// the roll; Healer: minus the HP its Heal restores before the roll; Reptomancer: the daggers
/// its turn adds less the ones that explode before it; Darkling: 1 when REINCARNATE's "REVIVE"
/// has run). It lasts for the path's roll.
pub fn set_hint(g: &mut Game, hint: i32) {
    debug_assert!(g.probe.on, "script_after runs only under a probe");
    g.probe.hint = hint;
}

/// The running path's [`set_hint`]; 0 in every real call.
#[inline]
pub fn hint(g: &Game) -> i32 {
    g.probe.hint
}

/// What a script may write on its own monster, saved around each path.
struct Saved {
    ai: MonsterAi,
    move_: Option<EnemyMoveInfo>,
    next_move: i8,
    intent: Intent,
    intent_dmg: i32,
    intent_base_dmg: i32,
    intent_multi_amt: i32,
    is_multi_dmg: bool,
    hist_len: usize,
    hist_last: Option<i8>,
}

fn save(g: &Game, m: MonRef) -> Saved {
    let mo = g.mons.get(m);
    Saved {
        ai: mo.ai.clone(),
        move_: mo.move_,
        next_move: mo.next_move,
        intent: mo.intent,
        intent_dmg: mo.intent_dmg,
        intent_base_dmg: mo.intent_base_dmg,
        intent_multi_amt: mo.intent_multi_amt,
        is_multi_dmg: mo.is_multi_dmg,
        hist_len: mo.move_history.len(),
        hist_last: mo.move_history.last().copied(),
    }
}

fn restore(g: &mut Game, m: MonRef, s: &Saved) {
    let mo = g.mons.get_mut(m);
    mo.ai.clone_from(&s.ai);
    mo.move_ = s.move_;
    mo.next_move = s.next_move;
    mo.intent = s.intent;
    mo.intent_dmg = s.intent_dmg;
    mo.intent_base_dmg = s.intent_base_dmg;
    mo.intent_multi_amt = s.intent_multi_amt;
    mo.is_multi_dmg = s.is_multi_dmg;
    // A script only pushes; [`as_if`] replaces or pops the last entry.
    mo.move_history.truncate(s.hist_len);
    if let Some(last) = s.hist_last {
        if mo.move_history.len() < s.hist_len {
            mo.move_history.push(last);
        } else if let Some(l) = mo.move_history.last_mut() {
            *l = last;
        }
    }
}

/// A probe may push a few moves onto the history before it restores: make the room now, so
/// that the pushes never reallocate (the game's next real push would have grown it anyway).
fn reserve_history(g: &mut Game, m: MonRef) {
    let h = &mut g.mons.get_mut(m).move_history;
    if h.capacity() - h.len() < 4 {
        h.reserve(4);
    }
}

#[derive(Clone, Copy)]
enum Script<'a> {
    /// `getMove(num)`.
    GetMove(i32),
    /// [`MonsterClass::script_after`] of an executed move.
    After(&'a EnemyMoveInfo),
}

/// How a path ended, for [`paths`]' sink.
#[derive(Clone, Copy, PartialEq)]
enum PathEnd {
    /// The script set a move: the monster's `move_` and `ai` are the outcome.
    Set,
    /// The script set nothing: no successor.
    Nothing,
    Roll,
    Reroll {
        lo: i32,
        hi: i32,
        /// Whether the script had set a move before the reroll.
        sets: bool,
    },
    /// A bound of the probe was hit: the path's mass is lost.
    Overflow,
}

/// Runs `script` on monster `m` once per path of its `aiRng` draws, from the monster's present
/// state; calls `sink(g, weight, end)` at each path's end, the monster still as the script left
/// it, then restores the monster. The probe state it finds is put back at the end, so a sink
/// may enumerate again ([`roll_into`] inside [`after_into`]).
fn paths(
    g: &mut Game,
    m: MonRef,
    script: Script<'_>,
    mut sink: impl FnMut(&mut Game, f64, PathEnd),
) {
    let saved = save(g, m);
    let outer = g.probe;
    g.probe = Probe {
        on: true,
        rolling: outer.rolling,
        ..Probe::IDLE
    };
    // A nested enumeration (the roll of a `script_after` path) runs under that path's hint.
    let carried = if outer.on { outer.hint } else { 0 };
    let mut budget = MAX_PATHS;
    loop {
        g.probe.begin_path();
        g.probe.hint = carried;
        match script {
            Script::GetMove(num) => monsters::get_move(g, m, num),
            Script::After(a) => monsters::script_after(g, m, a),
        }
        let p = g.probe;
        budget -= 1;
        if p.overflow || budget == 0 {
            // Past a bound (a reroll written as a bare draw and a recursion walks every value
            // and, on a cycle, never ends): the rest of the script's mass is given up.
            sink(g, p.weight, PathEnd::Overflow);
            restore(g, m, &saved);
            break;
        }
        let end = {
            match p.end {
                End::Roll => PathEnd::Roll,
                End::Reroll { lo, hi } => PathEnd::Reroll {
                    lo,
                    hi,
                    sets: p.sets > 0,
                },
                End::Open if p.sets > 0 => PathEnd::Set,
                End::Open => PathEnd::Nothing,
            }
        };
        sink(g, p.weight, end);
        debug_assert!(g.probe == p, "a sink left the probe as it found it");
        restore(g, m, &saved);
        if !g.probe.advance() {
            break;
        }
    }
    g.probe = outer;
}

/// Adds to `acc`, scaled by `scale`, the distribution of `rollMove()` on the monster as it
/// stands: `getMove(aiRng.random(99))`, every value with its inner draws, the rerolls solved
/// (module docs).
fn roll_into(g: &mut Game, m: MonRef, scale: f64, acc: &mut MoveDist) {
    let base_ai = g.mons.get(m).ai.clone();
    let base_len = g.mons.get(m).move_history.len();
    let mut ranges = [(0i32, 0i32); MAX_RANGES];
    let mut nr = 0usize;
    // (value, range index, weight)
    let mut trans = [(0u8, 0u8, 0f64); MAX_TRANS];
    let mut nt = 0usize;
    // The first roll's direct sets, in hundredths (a move every value sets sums to exactly 100).
    let mut first = MoveDist::new();
    for num in 0..100 {
        paths(g, m, Script::GetMove(num), |g, w, end| match end {
            PathEnd::Set => {
                let mo = g.mons.get(m);
                let mv = mo.move_.expect("a set leaves a move");
                first.add(mv, w, &mo.ai);
            }
            PathEnd::Nothing => {}
            PathEnd::Reroll { lo, hi, sets } => {
                // The reroll's values are run from the roll's own state: a script that wrote
                // before rerolling is not modelled.
                let mo = g.mons.get(m);
                let clean = !sets && mo.ai == base_ai && mo.move_history.len() == base_len;
                let j = match ranges[..nr].iter().position(|&r| r == (lo, hi)) {
                    Some(j) => Some(j),
                    None if nr < MAX_RANGES => {
                        ranges[nr] = (lo, hi);
                        nr += 1;
                        Some(nr - 1)
                    }
                    None => None,
                };
                match j {
                    Some(j) if clean && 0 <= lo && lo <= hi && hi <= 99 && nt < MAX_TRANS => {
                        trans[nt] = (num as u8, j as u8, w);
                        nt += 1;
                    }
                    _ => first.inexact = true,
                }
            }
            PathEnd::Roll | PathEnd::Overflow => first.inexact = true,
        });
    }
    for o in first.iter() {
        acc.add(o.mv, scale * o.p / 100.0, &o.ai);
    }
    acc.inexact |= first.inexact;
    acc.ai_conflict |= first.ai_conflict;
    if nt == 0 {
        return;
    }
    // x[j]: the mass that ever enters range j. x[j] = b[j] + sum_i x[i] * t[i][j], with b the
    // first roll's and t[i][j] the mass a value of range i sends to range j, averaged over i.
    let width = |j: usize| (ranges[j].1 - ranges[j].0 + 1) as f64;
    let inside = |j: usize, num: i32| ranges[j].0 <= num && num <= ranges[j].1;
    let mut a = [[0f64; MAX_RANGES + 1]; MAX_RANGES];
    for (j, row) in a.iter_mut().enumerate().take(nr) {
        row[j] = 1.0;
    }
    for &(num, j, w) in &trans[..nt] {
        let row = &mut a[j as usize];
        row[MAX_RANGES] += w / 100.0;
        for (i, v) in row.iter_mut().enumerate().take(nr) {
            if inside(i, num as i32) {
                *v -= w / width(i);
            }
        }
    }
    // Gauss-Jordan with partial pivoting on the nr x nr system (the last column is b).
    for c in 0..nr {
        let mut piv = c;
        for r in c + 1..nr {
            if a[r][c].abs() > a[piv][c].abs() {
                piv = r;
            }
        }
        if a[piv][c].abs() < 1e-12 {
            // A reroll loop that never leaves: the game would not return either.
            acc.inexact = true;
            return;
        }
        a.swap(c, piv);
        let d = a[c][c];
        for v in a[c].iter_mut() {
            *v /= d;
        }
        for r in 0..nr {
            if r != c {
                let f = a[r][c];
                if f != 0.0 {
                    let pivot = a[c];
                    for (v, p) in a[r].iter_mut().zip(pivot) {
                        *v -= f * p;
                    }
                }
            }
        }
    }
    // The values a reroll reaches, each with the mass that reaches it: their direct sets again.
    for num in 0..100 {
        let extra: f64 = (0..nr)
            .filter(|&j| inside(j, num))
            .map(|j| a[j][MAX_RANGES] / width(j))
            .sum();
        if extra <= 0.0 {
            continue;
        }
        paths(g, m, Script::GetMove(num), |g, w, end| {
            if end == PathEnd::Set {
                let mo = g.mons.get(m);
                let mv = mo.move_.expect("a set leaves a move");
                acc.add(mv, scale * w * extra, &mo.ai);
            }
        });
    }
}

/// Adds to `acc`, scaled by `scale`, the distribution of the move after `a` on the monster as
/// it stands (`a` set, about to execute): the class's [`MonsterClass::script_after`], its rolls
/// enumerated when `expand`. Returns the weight of the paths that roll (not added to `acc` when
/// `!expand`).
fn after_into(
    g: &mut Game,
    m: MonRef,
    a: &EnemyMoveInfo,
    scale: f64,
    acc: &mut MoveDist,
    expand: bool,
) -> f64 {
    let mut rolls = 0.0;
    paths(g, m, Script::After(a), |g, w, end| match end {
        PathEnd::Set => {
            let mo = g.mons.get(m);
            let mv = mo.move_.expect("a set leaves a move");
            acc.add(mv, scale * w, &mo.ai);
        }
        PathEnd::Nothing => {}
        PathEnd::Roll => {
            rolls += w;
            if expand {
                roll_into(g, m, scale * w, acc);
            }
        }
        PathEnd::Reroll { .. } | PathEnd::Overflow => acc.inexact = true,
    });
    rolls
}

/// Whether the intents are hidden from the player: Runic Dome.
pub fn hides_intents(g: &Game) -> bool {
    has_relic(g, RelicId::RunicDome)
}

/// The player's knowledge of one monster's current move under Runic Dome
/// ([`MonsterGroup::beliefs`]; module docs, "the recording rules").
///
/// **The mark of an unrecorded move** is a belief with nothing in it and `executed` false
/// ([`after_load`] seeds one for every monster that holds a move in a state read mid-fight):
/// the move was set where this game did not see it, so a roll that replaces it, or a set, is
/// not recorded either (it would be a function of that move); [`now`] answers
/// [`NowSource::Unrecorded`] until the monster executes a move ([`before_turn`] writes a belief
/// again).
#[derive(Clone, Debug, PartialEq)]
pub struct Belief {
    pub m: MonRef,
    /// The move was executed (public since `monsters::take_turn`) and none was set since: the
    /// history's last entry is no secret.
    pub executed: bool,
    /// `dist` is the turn's own set, which is still to come: the monster's next `set_move`
    /// leaves the belief as it is.
    pub turn_set: bool,
    pub dist: MoveDist,
}

/// Whether `b` is the mark of an unrecorded move ([`Belief`]).
fn unrecorded(b: &Belief) -> bool {
    b.dist.is_empty() && !b.executed
}

/// After a state reader built the game (`canonical::load`, once the player's relics are read):
/// under Runic Dome the group records beliefs from here on ([`MonsterGroup::hidden`]), but the
/// moves its monsters hold were set where this game did not see them: each gets the mark of an
/// unrecorded move ([`Belief`]).
pub(crate) fn after_load(g: &mut Game) {
    g.mons.hidden = hides_intents(g);
    if g.mons.hidden {
        let mons = &mut g.mons;
        for mo in mons.list.iter().chain(mons.pending.iter()) {
            if mo.move_.is_some() {
                mons.beliefs.push(Belief {
                    m: mo.r,
                    executed: false,
                    turn_set: false,
                    dist: MoveDist::new(),
                });
            }
        }
    }
}

/// Scratch groups [`first_moves`] builds at most to meet the fight's own (a Gremlin Gang is four
/// of eight in a random order).
const GROUPS: usize = 8_192;

/// After a state reader built a game that stands in a fight's first turn before any card was played
/// (`canonical::load`: a run resumed at the fight's door), under Runic Dome: the beliefs a game
/// played here holds there, instead of [`after_load`]'s marks. They are a function of what the
/// player sees (the encounter, its monsters) and of the scripts, never of a roll: the encounter is
/// built and rolled again on a copy, whose rolls fix their beliefs as any do ([`before_roll`]), and
/// the beliefs alone are taken, monster by monster, from the first copy with the same monsters in
/// the same places. **Taken only while they are the player's still:** a monster that has set a move
/// since its first roll (in its pre-battle action: Dead Adventurer's Lagavulin, awake; hurt by a
/// relic or a potion: a Writhing Mass rolls again) has a longer history than the copy's, and a card
/// played may have shown something of a move (Spot Weakness, [`learned`]): then nothing is taken.
pub(crate) fn first_moves(g: &mut Game) {
    let played = !g.am.cards_played_this_combat.is_empty();
    if !g.mons.hidden || g.am.turn != 1 || played {
        return;
    }
    let Some(key) = g.last_combat_metric_key else {
        return;
    };
    let mut s = g.clone();
    for _ in 0..GROUPS {
        crate::helpers::monster_helper::get_encounter(&mut s, key);
        if s.error.is_some() || s.mons.list.len() != g.mons.list.len() {
            return;
        }
        let (built, held) = (s.mons.list.iter(), g.mons.list.iter());
        if built.zip(held).any(|(a, b)| a.id != b.id) {
            continue;
        }
        // The amount a monster rolled when it was built (a Louse's bite, a Darkling's Nip) is the
        // held one's: a belief keeps the monster's own, seen or not (`MonsterKnow::rolled_seen`
        // says which, and what the player is shown for it).
        for (k, b) in g.mons.list.iter().enumerate() {
            if let Some(r) = monsters::rolled_damage(&s, b.id)
                && let Some(&mut n) = monsters::rolled_field(&mut b.ai.clone())
                && let Some(a) = s.mons.ref_at(k)
            {
                crate::determinize::set_rolled(&mut s, a, r, n);
            }
        }
        monsters::monster_group::init(&mut s);
        let (built, held) = (s.mons.list.iter(), g.mons.list.iter());
        if built
            .zip(held)
            .any(|(a, b)| a.move_history.len() != b.move_history.len())
        {
            return;
        }
        for (a, b) in s.mons.list.iter().zip(&g.mons.list) {
            let fixed = s.mons.beliefs.iter().find(|x| x.m == a.r);
            let mark = g.mons.beliefs.iter_mut().find(|x| x.m == b.r);
            if let (Some(fixed), Some(mark)) = (fixed, mark) {
                *mark = Belief {
                    m: b.r,
                    ..fixed.clone()
                };
            }
        }
        return;
    }
}

/// The belief of `m`, made (certain of nothing yet) if it has none. A full list first drops
/// the beliefs of monsters that are gone, so a fight that keeps spawning (Gremlin Leader) stays
/// within what [`reserve`] made room for.
fn belief_mut(g: &mut Game, m: MonRef) -> &mut Belief {
    let mons = &mut g.mons;
    let i = match mons.beliefs.iter().position(|b| b.m == m) {
        Some(i) => i,
        None => {
            if mons.beliefs.len() == mons.beliefs.capacity() {
                let (list, pending) = (&mons.list, &mons.pending);
                mons.beliefs.retain(|b| {
                    list.iter()
                        .chain(pending.iter())
                        .any(|x| x.r == b.m && !x.c.is_dead && !x.escaped)
                });
            }
            mons.beliefs.push(Belief {
                m,
                executed: true,
                turn_set: false,
                dist: MoveDist::new(),
            });
            mons.beliefs.len() - 1
        }
    };
    &mut mons.beliefs[i]
}

/// On the reset path (`monster_helper::get_encounter`, once the group is built and before its
/// monsters' first rolls): whether the group's sets record beliefs ([`MonsterGroup::hidden`]:
/// the player holds Runic Dome now), and room for the beliefs of the group and of everything it
/// can spawn.
pub(crate) fn reserve(g: &mut Game) {
    g.mons.hidden = hides_intents(g);
    if g.mons.hidden {
        let n: usize = g
            .mons
            .list
            .iter()
            .map(|m| 1 + monsters::spawn_tree(m.id))
            .sum();
        g.mons.beliefs.reserve(n);
    }
}

/// The monster `m` as if `a`, an outcome of the belief `of` about its current move, had been
/// set instead of the move it holds: `move_`, the history's last entry and the AI fields
/// (module docs). Not undone here: [`paths`]' restore, or the caller's.
pub fn as_if(g: &mut Game, m: MonRef, of: &MoveDist, a: &MoveOutcome) {
    let mo = g.mons.get_mut(m);
    let cur = mo.move_;
    if cur == Some(a.mv) {
        return;
    }
    if cur.and_then(|c| of.find(&c)).is_some_and(|t| t.ai != a.ai) {
        mo.ai.clone_from(&a.ai);
    }
    if cur.is_some_and(|c| c.next_move != -1) {
        mo.move_history.pop();
    }
    if a.mv.next_move != -1 {
        mo.move_history.push(a.mv.next_move);
    }
    mo.move_ = Some(a.mv);
}

/// Before a real roll (`abstract_monster::roll_move`) in a group that records beliefs: fixes
/// the belief about the move the roll is about to set (recording rule 1) and marks the roll as
/// running (the caller clears [`Probe::rolling`] after the roll).
pub(crate) fn before_roll(g: &mut Game, m: MonRef) {
    debug_assert!(!g.probe.on, "a real roll under a probe");
    if g.mons.beliefs.iter().any(|b| b.m == m && unrecorded(b)) {
        // The move this roll replaces was set unseen (a state read mid-fight): a roll from it
        // would be a function of that move. Nothing is recorded until the monster's turn.
        g.probe.rolling = true;
        return;
    }
    reserve_history(g, m);
    let mut d = MoveDist::new();
    let hidden = g
        .mons
        .beliefs
        .iter()
        .find(|b| b.m == m)
        .filter(|b| !b.executed && b.dist.len() > 1 && g.mons.get(m).move_.is_some())
        .map(|b| b.dist.clone());
    match hidden {
        // The move this roll replaces was never shown: the mixture over what it may be.
        Some(old) => {
            let saved = save(g, m);
            for a in old.iter() {
                as_if(g, m, &old, a);
                roll_into(g, m, a.p, &mut d);
                restore(g, m, &saved);
            }
            // A source whose outcome kept "the first" fields may have rolled from the wrong ones.
            d.inexact |= old.inexact || old.ai_conflict;
        }
        None => roll_into(g, m, 1.0, &mut d),
    }
    let b = belief_mut(g, m);
    b.dist = d;
    b.executed = false;
    b.turn_set = false;
    g.probe.rolling = true;
}

/// At the dispatcher of `takeTurn` (`monsters::take_turn`), in a group that records beliefs: the
/// executed move is public now, and a turn that sets the next move itself fixes the belief
/// about it here (recording rule 2).
pub(crate) fn before_turn(g: &mut Game, m: MonRef) {
    if g.probe.on {
        return;
    }
    let mo = g.mons.get(m);
    // `takeTurn` switches on `nextMove`, the intent's copy of the set move.
    let a = match mo.move_ {
        Some(mv) if mv.next_move == mo.next_move => mv,
        _ => EnemyMoveInfo {
            next_move: mo.next_move,
            intent: mo.intent,
            base_damage: mo.intent_base_dmg,
            multiplier: if mo.is_multi_dmg {
                mo.intent_multi_amt
            } else {
                0
            },
            is_multi_damage: mo.is_multi_dmg,
        },
    };
    reserve_history(g, m);
    let mut d = MoveDist::new();
    let rolls = after_into(g, m, &a, 1.0, &mut d, false);
    let ai = g.mons.get(m).ai.clone();
    let b = belief_mut(g, m);
    b.executed = true;
    if rolls == 0.0 && !d.is_empty() {
        b.dist = d;
        b.turn_set = true;
    } else {
        b.dist = MoveDist::one_hot(a, &ai);
        b.turn_set = false;
    }
}

/// After a `set_move` outside a roll and outside a probe, in a group that records beliefs: the
/// turn's own set leaves the belief [`before_turn`] fixed; any other is a trigger the player
/// sees (recording rules 2 and 3).
pub(crate) fn note_set(g: &mut Game, m: MonRef) {
    let mo = g.mons.get(m);
    let Some(mv) = mo.move_ else { return };
    let ai = mo.ai.clone();
    let b = belief_mut(g, m);
    if unrecorded(b) {
        // The move this set replaces was set unseen: nothing is recorded until the turn.
        return;
    }
    if b.turn_set {
        b.turn_set = false;
    } else {
        b.dist = MoveDist::one_hot(mv, &ai);
    }
    b.executed = false;
}

/// The player learned a predicate of the move `m` holds: a public effect showed whether the
/// current move satisfies `pred`, and `seen` is what it showed (the value game logic computed
/// from the move). **Bayes' rule on a public observation:** the belief keeps the outcomes that
/// agree with `seen`, their probabilities scaled back to the belief's total, and that is what
/// [`now`], [`next`] and the determinizer's worlds (`crate::determinize`) use from then on. In
/// a world's own line `seen` is the sampled move's, so the line's belief is the belief of a
/// player who saw that line.
///
/// The callers are the three cards that read the target's intent and show the result: Spot
/// Weakness (`SpotWeaknessAction`: Strength or the thought bubble, "the intent has a damage
/// number"), Go for the Eyes (`ForTheEyesAction`: Weak or none, the same predicate, while the
/// monster can take a power) and Fear No Evil (`FearNoEvilAction`: Calm or not, "the intent is
/// an attack", while the player is not in Calm already). A caller calls only where the player
/// can tell the two results apart, after the read's mark (`crate::world::mark_move_read`).
///
/// Nothing is learned of a move on screen, a certain belief, an executed move or the mark of
/// an unrecorded move. If no outcome agrees with what was seen (a belief that does not hold
/// the true move: a class not audited), nothing sound is known: the belief becomes the mark of
/// an unrecorded move ([`Belief`]) until the monster's turn.
pub fn learned(g: &mut Game, m: MonRef, seen: bool, pred: impl Fn(&EnemyMoveInfo) -> bool) {
    if !g.mons.hidden || g.probe.on {
        return;
    }
    let Some(b) = g.mons.beliefs.iter_mut().find(|b| b.m == m) else {
        return;
    };
    if b.executed || b.dist.len() <= 1 {
        return;
    }
    let d = &mut b.dist;
    let total = d.total();
    let (mut kept, mut w) = (0.0, 0usize);
    for i in 0..d.n as usize {
        let o = d.out[i].take().expect("an outcome below `n`");
        if pred(&o.mv) == seen {
            kept += o.p;
            d.out[w] = Some(o);
            w += 1;
        }
    }
    d.n = w as u8;
    if kept > 0.0 {
        for o in d.out[..w].iter_mut().flatten() {
            o.p = o.p * total / kept;
        }
    } else {
        d.clear();
    }
}

/// Where [`now`]'s answer comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NowSource {
    /// No move to know: none set yet, or the monster is dying or escaping. (A half-dead
    /// monster holds a move to know: COUNT, REINCARNATE, REBIRTH.)
    None,
    /// The intent is on screen: one-hot on the set move.
    Shown,
    /// Runic Dome: the recorded belief.
    Belief,
    /// Runic Dome, but this game did not see the move set under it (a loaded state, a relic
    /// handed over mid-fight; module docs): one-hot on the **true** move, which the player does
    /// not know.
    Unrecorded,
}

/// `P(now)`: the distribution of the move `m` holds, as the player knows it (module docs).
pub fn now(g: &Game, m: MonRef, out: &mut MoveDist) -> NowSource {
    out.clear();
    let mo = g.mons.get(m);
    let Some(mv) = mo.move_ else {
        return NowSource::None;
    };
    if mo.c.is_dying || mo.c.is_escaping {
        return NowSource::None;
    }
    if hides_intents(g) {
        if let Some(b) = g.mons.beliefs.iter().find(|b| b.m == m)
            && !b.dist.is_empty()
        {
            out.clone_from(&b.dist);
            return NowSource::Belief;
        }
        out.add(mv, 1.0, &mo.ai);
        return NowSource::Unrecorded;
    }
    out.add(mv, 1.0, &mo.ai);
    NowSource::Shown
}

/// `P(next)`: the distribution of the move after the one `m` holds (module docs). The game is
/// the same after the call as before it. Under Dome the AI fields after the next move can
/// depend on the hidden current one (Writhing Mass's `usedMegaDebuff`, set when MEGA_DEBUFF
/// executes): an outcome then keeps the first it met and [`MoveDist::ai_conflict`] is set.
pub fn next(g: &mut Game, m: MonRef, out: &mut MoveDist) -> NowSource {
    let mut cur = MoveDist::new();
    let src = now(g, m, &mut cur);
    out.clear();
    if cur.is_empty() {
        return src;
    }
    reserve_history(g, m);
    let saved = save(g, m);
    for a in cur.iter() {
        as_if(g, m, &cur, a);
        after_into(g, m, &a.mv, a.p, out, true);
        restore(g, m, &saved);
    }
    // A source whose outcome kept "the first" fields may have rolled from the wrong ones.
    out.inexact |= cur.inexact || cur.ai_conflict;
    src
}

/// The distribution of a roll made now (`rollMove()` on the monster as it stands, its true
/// history included): what [`before_roll`] records when the last move was executed. The game is
/// the same after the call as before it.
pub fn roll_dist(g: &mut Game, m: MonRef, out: &mut MoveDist) {
    out.clear();
    reserve_history(g, m);
    roll_into(g, m, 1.0, out);
}

/// The distribution of the move after `a` on the monster as it stands, by the class's
/// [`MonsterClass::script_after`]: one conditional of [`next`]. The game is the same after the
/// call as before it.
pub fn after_dist(g: &mut Game, m: MonRef, a: &EnemyMoveInfo, out: &mut MoveDist) {
    out.clear();
    reserve_history(g, m);
    after_into(g, m, a, 1.0, out, true);
}
