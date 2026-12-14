//! Java: com/megacrit/cardcrawl/monsters/beyond/Reptomancer.java (M5, track MBE).
//!
//! The A3 damage, the A8 HP and the A18 daggers per spawn are ported literally; A0 and A20 are
//! verified by lockstep (the spec's `ascension`). SPAWN_DAGGER builds new Snake Daggers in the
//! first free (null, dead or escaped) slots of `daggers` and queues each through
//! `SpawnMonsterAction(dagger, true)` (a minion: the action builds `new MinionPower(dagger)`
//! through this class's constructor, docs/PORTING.md); the dead stay listed, so the class
//! respawns without bound. Its death kills every other living monster through SuicideActions.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::common::spawn_monster_action::SpawnMonsterAction;
use crate::actions::common::suicide_action::SuicideAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::actions::utility::hide_health_bar_action::HideHealthBarAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::MonsterId;
use crate::monsters::beyond::snake_dagger;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{Power, PowerCtor, minion_power, weak_power};
use crate::{rng, site};

/// `Reptomancer`.
pub struct Reptomancer;

/// The generated id the class registers under (`MonsterId::Reptomancer`).
pub const ID: MonsterId = MonsterId::Reptomancer;

crate::java_fields! {
    /// J:monsters/beyond/Reptomancer.java:46-48. `daggers` is an `AbstractMonster[4]`
    /// (canonical type `creatures`): the slots the spawns fill.
    pub struct Fields {
        daggers_per_spawn: i32 = "daggersPerSpawn",
        daggers: [Option<MonRef>; 4] = "daggers",
        first_move: bool = "firstMove",
    }
}

/// `SNAKE_STRIKE` (:41).
pub const SNAKE_STRIKE: i8 = 1;
/// `SPAWN_DAGGER` (:42).
pub const SPAWN_DAGGER: i8 = 2;
/// `BIG_BITE` (:43).
pub const BIG_BITE: i8 = 3;

/// `POSX` (:44): the dagger slots' x offsets (the encounter and SPAWN_DAGGER read them).
pub const POSX: [f32; 4] = [210.0, -220.0, 180.0, -250.0];
/// `POSY` (:45).
pub const POSY: [f32; 4] = [75.0, 115.0, 345.0, 335.0];

const LEAF_FIRST_SPAWN: usize = 0;
const LEAF_LT33_SNAKE_STRIKE: usize = 1;
const LEAF_LT33_REROLL_AFTER_STRIKE: usize = 2;
const LEAF_LT66_SPAWN: usize = 3;
const LEAF_LT66_STRIKE_CANNOT_SPAWN: usize = 4;
const LEAF_LT66_STRIKE_AFTER_SPAWNS: usize = 5;
const LEAF_GE66_BIG_BITE: usize = 6;
const LEAF_GE66_REROLL_AFTER_BITE: usize = 7;

/// `new Reptomancer()` (:50-81); the monster joins the current group. Two `monsterHpRng` draws:
/// `super(…)`'s max HP argument `monsterHpRng.random(180, 190)` (`offsetX -20.0F, offsetY
/// 10.0F`), then `setHp(190, 200)` from A8 (else `setHp(180, 190)`); `daggersPerSpawn` 2 from
/// A18 (else 1); the DamageInfos 16 and 34 from A3 (else 13 and 30).
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    let max_health = rng!(
        g,
        MonsterHpRng.random_range(180, 190),
        site!("Reptomancer#<init>")
    );
    // The field initialisers (:47-48) run after `super(...)`, before the body:
    // `daggers = new AbstractMonster[4]`, `firstMove = true`.
    let ai = MonsterAi::Reptomancer(Fields {
        daggers_per_spawn: 0,
        daggers: [None; 4],
        first_move: true,
    });
    g.mons.push_new(r, ID, max_health, -20.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Elite;
    // loadAnimation: cosmetic
    let per_spawn = if g.ascension_level >= 18 { 2 } else { 1 };
    Reptomancer::f_mut(g, r).daggers_per_spawn = per_spawn;
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 190, 200);
    } else {
        abstract_monster::set_hp(g, r, 180, 190);
    }
    let (strike, bite) = if g.ascension_level >= 3 {
        (16, 34)
    } else {
        (13, 30)
    };
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(Some(me), strike));
    mo.damage.push(DamageInfo::normal(Some(me), bite));
    // the idle track, the mixes and the MathUtils.random() animation time: cosmetic
    r
}

/// `new MinionPower(m)` for SpawnMonsterAction (J:actions/common/SpawnMonsterAction.java:67);
/// MinionPower takes no amount.
fn minion(owner: Creature, _amount: i32) -> Power {
    minion_power::new(owner)
}

/// `canSpawn()` (:165-175): at most 3 other monsters not dying (the list, escaped ones included).
fn can_spawn(g: &Game, me: MonRef) -> bool {
    let alive = g
        .mons
        .list
        .iter()
        .filter(|m| m.r != me && !m.c.is_dying)
        .count();
    // Not Java: `+ hint`, what a hypothetical turn changes of that count before its roll
    // (`crate::move_dist`, [`Reptomancer::script_after`]; 0 in every real call).
    alive as i32 + crate::move_dist::hint(g) <= 3
}

/// Not Java (`crate::move_dist`): whether `d` is a Snake Dagger that dies before the
/// Reptomancer at list position `at` takes its coming turn: listed before it (the monsters take
/// their turns in list order, each one's actions run out before the next's `takeTurn`) and
/// holding EXPLODE, whose `LoseHPAction` kills it. A dagger's move is no secret, under Runic
/// Dome either: its script is fixed (WOUND, then EXPLODE).
fn explodes_before(g: &Game, d: MonRef, at: usize) -> bool {
    let mo = g.mons.get(d);
    mo.id == snake_dagger::ID
        && !mo.c.is_dying
        && mo
            .move_
            .is_some_and(|mv| mv.next_move == snake_dagger::EXPLODE)
        && g.mons.position(d).is_some_and(|i| i < at)
}

/// `setMove(1, ATTACK_DEBUFF, damage.get(0).base, 2, true)`.
fn set_snake_strike(g: &mut Game, m: MonRef) {
    let dmg = g.mons.get(m).damage[0].base;
    abstract_monster::set_move(g, m, SNAKE_STRIKE, Intent::AttackDebuff, dmg, 2, true);
}

/// `setMove(2, UNKNOWN)`.
fn set_spawn(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_named(g, m, SPAWN_DAGGER, Intent::Unknown);
}

/// `setMove(3, ATTACK, damage.get(1).base)`.
fn set_big_bite(g: &mut Game, m: MonRef) {
    let dmg = g.mons.get(m).damage[1].base;
    abstract_monster::set_move_dmg(g, m, BIG_BITE, Intent::Attack, dmg);
}

impl MonsterClass for Reptomancer {
    /// Everything the class creates (MinionPower, WeakPower, the Snake Daggers through
    /// SpawnMonsterAction, SuicideAction, HideHealthBarAction, ApplyPowerAction,
    /// ChangeStateAction, DamageAction, RollMoveAction and the Wait, VFX and attack-animation
    /// placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("SNAKE_STRIKE", SNAKE_STRIKE),
        ("SPAWN_DAGGER", SPAWN_DAGGER),
        ("BIG_BITE", BIG_BITE),
    ];

    /// The A0 `getMove` leaves, in source order (:199-226): the first move (a spawn); below 33
    /// Snake Strike unless it was the last move (then a reroll on `aiRng.random(33, 99)`); below
    /// 66 a spawn unless the last two were spawns or `canSpawn()` fails (Snake Strike in both
    /// cases); 66 and up Big Bite unless it was the last move (then a reroll on
    /// `aiRng.random(65)`).
    const AI_LEAVES: &'static [&'static str] = &[
        "first_spawn",
        "lt33_snake_strike",
        "lt33_reroll_after_strike",
        "lt66_spawn",
        "lt66_strike_cannot_spawn",
        "lt66_strike_after_spawns",
        "ge66_big_bite",
        "ge66_reroll_after_bite",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it rerolls (the helpers) and reads `firstMove` (cleared by the first roll),
    /// `lastMove`/`lastTwoMoves` and `canSpawn()`: the other listed monsters not dying (a dying
    /// dagger is out of the count at once, and its slot is free at once: `isDying` both times).
    /// `takeTurn` changes no field the script reads and always queues the roll, but that count
    /// moves before the roll: [`Reptomancer::script_after`].
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): what the coming turn changes of `canSpawn()`'s count
    /// before its `RollMoveAction`, through the probe's hint. A dagger listed before the
    /// Reptomancer that holds EXPLODE is dead by then ([`explodes_before`]); SPAWN_DAGGER's
    /// `SpawnMonsterAction`s (:137-144) have listed its new daggers, `daggersPerSpawn` of them
    /// or as many as there are free slots (empty, a dead dagger's, or one of those exploding
    /// daggers'). A dagger listed after the Reptomancer explodes after the roll. Every move is
    /// followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        let at = g.mons.position(m).unwrap_or(0);
        let exploding = g.mons.list[..at]
            .iter()
            .filter(|d| explodes_before(g, d.r, at))
            .count();
        let mut spawned = 0;
        if a.next_move == SPAWN_DAGGER {
            let f = Self::f(g, m);
            let free = f
                .daggers
                .iter()
                .filter(|s| {
                    s.is_none_or(|d| {
                        g.mons.get(d).is_dead_or_escaped() || explodes_before(g, d, at)
                    })
                })
                .count();
            spawned = free.min(f.daggers_per_spawn.max(0) as usize);
        }
        crate::move_dist::set_hint(g, spawned as i32 - exploding as i32);
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:84-98): over the group's list (an enhanced-for whose body only
    /// queues and writes the slots), `ApplyPowerAction(m, m, new MinionPower(this))` for every
    /// monster whose id is not the Reptomancer's (the three-argument form: stack amount = the
    /// power's amount, -1; the power's owner is the Reptomancer), and each Snake Dagger goes in
    /// slot 0 when it is listed after the Reptomancer, else slot 1.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let my_pos = g.mons.position(m);
        let mut mi = 0;
        while let Some(o) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            let other = g.mons.get(o).id;
            if other != ID {
                let target = Creature::Monster(o);
                let p = minion_power::new(Creature::Monster(m));
                let stack = p.amount;
                let a = ApplyPowerAction::new(g, Some(target), Some(target), p, stack);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            if other == snake_dagger::ID {
                let slot = if g.mons.position(o) > my_pos { 0 } else { 1 };
                Self::f_mut(g, m).daggers[slot] = Some(o);
            }
            mi += 1;
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    /// `takeTurn()` (:101-163). SNAKE_STRIKE: the "ATTACK" state, a Wait, then twice a bite VFX
    /// and `damage.get(0)`, then Weak 1 on the player (`WeakPower(player, 1, true)`, stack 1).
    /// SPAWN_DAGGER: the "SUMMON" state, a Wait, then over the four slots until
    /// `daggersPerSpawn` are spawned: a slot that is null or holds a dead or escaped dagger
    /// gets `new SnakeDagger(POSX[i], POSY[i])` (its `monsterHpRng` draw now) and a
    /// `SpawnMonsterAction(dagger, true)`. BIG_BITE: the fast attack animation, a bite VFX and
    /// `damage.get(1)`. Then the RollMoveAction. The bite effects' `MathUtils.random(-50, 50)`
    /// offsets are unseeded and cosmetic.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            SNAKE_STRIKE => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                // WaitAction(0.3F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                for _ in 0..2 {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 0 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
                let p = weak_power::new(Creature::Player, 1, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            SPAWN_DAGGER => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "SUMMON")));
                // WaitAction(0.5F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let per_spawn = Self::f(g, m).daggers_per_spawn;
                let mut spawned = 0;
                let mut i = 0;
                while spawned < per_spawn && i < 4 {
                    let slot = Self::f(g, m).daggers[i];
                    let free = match slot {
                        None => true,
                        Some(d) => g.mons.get(d).is_dead_or_escaped(),
                    };
                    if free {
                        let d = snake_dagger::new(g, POSX[i], POSY[i]);
                        Self::f_mut(g, m).daggers[i] = Some(d);
                        g.mons.detach(d);
                        let a = SpawnMonsterAction::new(d, Some(PowerCtor(minion)));
                        add_to_bottom(g, Action::SpawnMonster(a));
                        spawned += 1;
                    }
                    i += 1;
                }
            }
            BIG_BITE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `damage(info)` (:178-184): `super.damage(info)`, then the "Hurt" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `die()` (:187-196): `super.die()`, then over the room's list (an enhanced-for whose body
    /// only queues) for every monster not dead and not dying, `HideHealthBarAction(m)` then
    /// `SuicideAction(m)` (`triggerRelics` true), each at the top (so the suicide runs first).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        let mut mi = 0;
        while let Some(o) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            let c = &g.mons.get(o).c;
            if !c.is_dead && !c.is_dying {
                let a = HideHealthBarAction::new(Creature::Monster(o));
                add_to_top(g, Action::HideHealthBar(a));
                add_to_top(g, Action::Suicide(SuicideAction::new(o, true)));
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    /// `getMove(num)` (:199-226). The rerolls (`getMove(aiRng.random(33, 99))` after a Snake
    /// Strike below 33, `getMove(aiRng.random(65))` after a Big Bite at 66 and up) recurse.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if Self::f(g, m).first_move {
            Self::f_mut(g, m).first_move = false;
            cov_leaf!(g, ID, LEAF_FIRST_SPAWN);
            set_spawn(g, m);
        } else if num < 33 {
            if !abstract_monster::last_move(g, m, SNAKE_STRIKE) {
                cov_leaf!(g, ID, LEAF_LT33_SNAKE_STRIKE);
                set_snake_strike(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_LT33_REROLL_AFTER_STRIKE);
                abstract_monster::get_move_random_range(g, m, 33, 99, site!("Reptomancer#getMove"));
            }
        } else if num < 66 {
            if !abstract_monster::last_two_moves(g, m, SPAWN_DAGGER) {
                if can_spawn(g, m) {
                    cov_leaf!(g, ID, LEAF_LT66_SPAWN);
                    set_spawn(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_LT66_STRIKE_CANNOT_SPAWN);
                    set_snake_strike(g, m);
                }
            } else {
                cov_leaf!(g, ID, LEAF_LT66_STRIKE_AFTER_SPAWNS);
                set_snake_strike(g, m);
            }
        } else if !abstract_monster::last_move(g, m, BIG_BITE) {
            cov_leaf!(g, ID, LEAF_GE66_BIG_BITE);
            set_big_bite(g, m);
        } else {
            cov_leaf!(g, ID, LEAF_GE66_REROLL_AFTER_BITE);
            abstract_monster::get_move_random(g, m, 65, site!("Reptomancer#getMove"));
        }
    }

    /// `changeState(key)` (:229-239): "ATTACK" and "SUMMON" play animations only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// One SPAWN_DAGGER round at A18 (two daggers; one below), the lists the combat's reset path
    /// reserves.
    fn spawns() -> &'static [MonsterId] {
        &[MonsterId::Dagger, MonsterId::Dagger]
    }

    /// SPAWN_DAGGER refills every slot whose dagger died or escaped, the dead staying listed
    /// (:137-144), without bound.
    fn respawns_without_bound() -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Reptomancer combat at its first decision (the pre-battle actions have run).
    fn reptomancer(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(13, EncounterId::Reptomancer);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[1].r;
        (g, r)
    }

    /// Java-cited (J:monsters/beyond/Reptomancer.java:50-98; MonsterHelper.java:442-450): a dagger,
    /// the Reptomancer, a dagger; ELITE; the A3/A8/A18 values; after the pre-battle actions
    /// slot 0 holds the dagger listed after it and slot 1 the one before, both Minions, and the
    /// first move is a spawn.
    #[test]
    fn encounter_and_constructor() {
        for (asc, hp, dmg, per) in [
            (0, 180..=190, (13, 30), 1),
            (3, 180..=190, (16, 34), 1),
            (8, 190..=200, (16, 34), 1),
            (18, 190..=200, (16, 34), 2),
        ] {
            let (g, r) = reptomancer(asc);
            assert_eq!(g.mons.list.len(), 3);
            let mo = g.mons.get(r);
            assert_eq!((mo.id, mo.ty), (ID, EnemyType::Elite));
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!((mo.damage[0].base, mo.damage[1].base), dmg, "A{asc}");
            assert_eq!(mo.move_.unwrap().next_move, SPAWN_DAGGER);
            let f = Reptomancer::f(&g, r);
            assert_eq!(f.daggers_per_spawn, per, "A{asc}");
            assert!(!f.first_move);
            assert_eq!(
                f.daggers,
                [Some(g.mons.list[2].r), Some(g.mons.list[0].r), None, None]
            );
            for k in [0, 2] {
                let d = g.mons.list[k].r;
                assert_eq!(g.mons.get(d).id, MonsterId::Dagger);
                assert!(crate::creature::has_power(
                    &g,
                    Creature::Monster(d),
                    PowerId::Minion
                ));
            }
            assert!(!crate::creature::has_power(
                &g,
                Creature::Monster(r),
                PowerId::Minion
            ));
        }
    }

    /// :199-226: the bands and their last-move rules; `canSpawn()` (:165-175) fails with four
    /// others alive, so below 66 it strikes instead.
    #[test]
    fn get_move_leaves() {
        let (mut g, m) = reptomancer(0);
        g.mons.get_mut(m).move_history.clear();
        Reptomancer::get_move(&mut g, m, 10);
        let mv = g.mons.get(m).move_.unwrap();
        assert_eq!(
            (
                mv.next_move,
                mv.base_damage,
                mv.multiplier,
                mv.is_multi_damage
            ),
            (SNAKE_STRIKE, 13, 2, true)
        );
        // Below 33 after a Snake Strike: one `aiRng.random(33, 99)` draw, then a spawn or a bite.
        let counter = g.rng.ai.counter;
        Reptomancer::get_move(&mut g, m, 10);
        assert_eq!(g.rng.ai.counter, counter + 1);
        let mv = g.mons.get(m).move_.unwrap().next_move;
        assert!(mv == SPAWN_DAGGER || mv == BIG_BITE, "{mv}");
        g.mons.get_mut(m).move_history.clear();
        Reptomancer::get_move(&mut g, m, 50);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, SPAWN_DAGGER);
        Reptomancer::get_move(&mut g, m, 50);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, SPAWN_DAGGER);
        Reptomancer::get_move(&mut g, m, 50);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, SNAKE_STRIKE);
        Reptomancer::get_move(&mut g, m, 80);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, BIG_BITE);
        let counter = g.rng.ai.counter;
        Reptomancer::get_move(&mut g, m, 80);
        assert_eq!(g.rng.ai.counter, counter + 1);
        let mv = g.mons.get(m).move_.unwrap().next_move;
        assert!(mv != BIG_BITE, "{mv}");
        // Four others alive: no spawn below 66.
        for k in 0..2 {
            let d = snake_dagger::new(&mut g, 0.0, 0.0);
            assert_eq!(g.mons.get(d).id, MonsterId::Dagger);
            let _ = k;
        }
        assert!(!can_spawn(&g, m));
        g.mons.get_mut(m).move_history.clear();
        Reptomancer::get_move(&mut g, m, 50);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, SNAKE_STRIKE);
    }

    /// :132-145 at A18 with both daggers dead: the spawn fills slots 0 and 1 with two new
    /// daggers (two `monsterHpRng` draws), each a pending `SpawnMonsterAction(dagger, true)`;
    /// after the queue drains both are listed by smart positioning and are Minions, and the
    /// dead daggers stay listed.
    #[test]
    fn spawn_refills_dead_slots() {
        let (mut g, m) = reptomancer(18);
        let dead: Vec<MonRef> = [0, 2].iter().map(|&k| g.mons.list[k].r).collect();
        for &d in &dead {
            let c = &mut g.mons.get_mut(d).c;
            c.is_dying = true;
            c.is_dead = true;
            c.hp = 0;
        }
        g.mons.get_mut(m).next_move = SPAWN_DAGGER;
        let n = g.am.actions.len();
        let counter = g.rng.monster_hp.counter;
        Reptomancer::take_turn(&mut g, m);
        assert_eq!(g.rng.monster_hp.counter, counter + 2);
        let classes: Vec<&str> = g.am.actions.iter().skip(n).map(|a| a.class()).collect();
        assert_eq!(
            classes,
            [
                "actions.common.ChangeStateAction",
                "actions.utility.WaitAction",
                "actions.common.SpawnMonsterAction",
                "actions.common.SpawnMonsterAction",
                "actions.common.RollMoveAction",
            ]
        );
        assert_eq!(g.mons.pending.len(), 2);
        let news: Vec<MonRef> = g.mons.pending.iter().map(|k| k.r).collect();
        assert_eq!(
            Reptomancer::f(&g, m).daggers,
            [Some(news[0]), Some(news[1]), None, None]
        );
        g.am.turn_has_ended = true;
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        assert!(g.mons.pending.is_empty());
        assert_eq!(g.mons.list.len(), 5);
        for &d in &news {
            assert!(g.mons.position(d).is_some());
            assert!(crate::creature::has_power(
                &g,
                Creature::Monster(d),
                PowerId::Minion
            ));
            assert_eq!(
                g.mons.get(d).move_history.len(),
                1,
                "one rollMove at the spawn"
            );
        }
        for &d in &dead {
            assert!(g.mons.get(d).c.is_dead);
        }
    }

    /// :187-196: the Reptomancer's death queues, at the top, a HideHealthBarAction and a
    /// SuicideAction for every other monster not dead or dying (the suicide above the hide).
    #[test]
    fn death_kills_the_daggers() {
        let (mut g, m) = reptomancer(0);
        let n = g.am.actions.len();
        Reptomancer::die(&mut g, m);
        assert!(g.mons.get(m).c.is_dying);
        let classes: Vec<&str> = g.am.actions.iter().map(|a| a.class()).collect();
        assert_eq!(classes.len(), n + 4);
        assert_eq!(
            &classes[..4],
            [
                "actions.common.SuicideAction",
                "actions.utility.HideHealthBarAction",
                "actions.common.SuicideAction",
                "actions.utility.HideHealthBarAction",
            ]
        );
    }

    /// :187-196 drained (not Java: `MonsterKnow::suicide_hp`, the env's record of the HP a
    /// SuicideAction took): a dagger alive at the Reptomancer's death keeps its HP there, a
    /// dagger already dying is skipped and stays at -1, and the Reptomancer (dead by its own
    /// `die()`, no SuicideAction) stays at -1; the fight ends won.
    #[test]
    fn suicide_hp_records_the_hp_the_action_took() {
        let (mut g, m) = reptomancer(0);
        let (dying, alive) = (g.mons.list[0].r, g.mons.list[2].r);
        g.mons.get_mut(dying).c.is_dying = true;
        let hp = g.mons.get(alive).c.hp;
        assert!(hp > 0);
        Reptomancer::die(&mut g, m);
        g.am.turn_has_ended = true;
        assert_eq!(
            run_until_decision(&mut g),
            Decision::Terminal(crate::game::Outcome::CombatWon)
        );
        assert_eq!(g.mons.get(alive).know.suicide_hp, hp);
        assert_eq!(g.mons.get(alive).c.hp, 0);
        assert!(g.mons.get(alive).c.is_dead);
        assert_eq!(g.mons.get(dying).know.suicide_hp, -1);
        assert_eq!(g.mons.get(m).know.suicide_hp, -1);
    }
}
