//! Java: com/megacrit/cardcrawl/monsters/beyond/GiantHead.java (M5, track MBE).
//!
//! The A3 death damage, the A8 HP and the A18 countdown start are ported literally; A0 and A20
//! are verified by lockstep (the spec's `ascension`). Its countdown (`count`) is public state:
//! the shout shows it every turn and the IT_IS_TIME intent grows with it.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{slow_power, weak_power};

/// `GiantHead`.
pub struct GiantHead;

/// The generated id the class registers under (`MonsterId::GiantHead`).
pub const ID: MonsterId = MonsterId::GiantHead;

crate::java_fields! {
    /// J:monsters/beyond/GiantHead.java:38-42
    pub struct Fields {
        starting_death_dmg: i32 = "startingDeathDmg",
        count: i32 = "count",
    }
}

/// `GLARE` (:39).
pub const GLARE: i8 = 1;
/// `IT_IS_TIME` (:40).
pub const IT_IS_TIME: i8 = 2;
/// `COUNT` (:41).
pub const COUNT: i8 = 3;

const LEAF_IT_IS_TIME: usize = 0;
const LEAF_LT50_GLARE: usize = 1;
const LEAF_LT50_COUNT_AFTER_GLARES: usize = 2;
const LEAF_GE50_COUNT: usize = 3;
const LEAF_GE50_GLARE_AFTER_COUNTS: usize = 4;

/// `new GiantHead()` (:44-73); the monster joins the current group. `super(…, 500, …, offsetX
/// -70.0F, offsetY 40.0F)`, then one `monsterHpRng` draw (`setHp(520, 520)` from A8, else
/// `setHp(500, 500)`: a draw either way), `startingDeathDmg` 40 from A3 (else 30), and the
/// eight DamageInfos: 13, then the death damage rising by 5 up to +30.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialiser (:42) runs after `super(...)`, before the body: `count = 5`.
    let ai = MonsterAi::GiantHead(Fields {
        starting_death_dmg: 0,
        count: 5,
    });
    g.mons.push_new(r, ID, 500, -70.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Elite;
    // dialogX/Y, loadAnimation, the idle track's MathUtils.random() time and scale: cosmetic
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 520, 520);
    } else {
        abstract_monster::set_hp(g, r, 500, 500);
    }
    let sdd = if g.ascension_level >= 3 { 40 } else { 30 };
    GiantHead::f_mut(g, r).starting_death_dmg = sdd;
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(Some(me), 13));
    for k in 0..7 {
        mo.damage.push(DamageInfo::normal(Some(me), sdd + 5 * k));
    }
    r
}

/// `playSfx()` (:110-119): `MathUtils.random(2)` (unseeded) picks the sound key only; one
/// SFXAction at the bottom either way.
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

// `playDeathSfx()` (:121-130): an unseeded `MathUtils.random(2)` and a sound: nothing queued.
// `getTimeQuote()` (:132-139): an unseeded `MathUtils.random(0, 3)` picks the shout's text.

impl MonsterClass for GiantHead {
    /// Everything the class creates (SlowPower, WeakPower, ApplyPowerAction, DamageAction,
    /// RollMoveAction, SFXAction and the Shout placeholder) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("GLARE", GLARE),
        ("IT_IS_TIME", IT_IS_TIME),
        ("COUNT", COUNT),
    ];

    /// The A0 `getMove` leaves, in source order (:148-169): the countdown's end (IT_IS_TIME every
    /// turn once `count` is at most 1), then below 50 Glare unless the last two were Glares (then
    /// Count), else Count unless the last two were Counts (then Glare).
    const AI_LEAVES: &'static [&'static str] = &[
        "it_is_time",
        "lt50_glare",
        "lt50_count_after_glares",
        "ge50_count",
        "ge50_glare_after_counts",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing, lowers `count` on every path (the same on each) and reads `count`
    /// and `lastTwoMoves`; `takeTurn` changes no field it reads and always queues the roll: the
    /// default `script_after`. (`usePreBattleAction` lowers `count` once more from A18, after
    /// the spawn's roll and before the first decision.)
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:76-81): `ApplyPowerAction(this, this, new SlowPower(this, 0))`
    /// (the three-argument form: stack amount = the power's amount, 0), and from A18 the
    /// countdown starts one lower.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = slow_power::new(me, 0);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
        if g.ascension_level >= 18 {
            Self::f_mut(g, m).count -= 1;
        }
    }

    /// `takeTurn()` (:84-108). GLARE: the sound, the countdown shout (display) and Weak 1 on
    /// the player (`WeakPower(player, 1, true)`, stack 1). IT_IS_TIME: the sound, the quote, and
    /// `damage.get(1 - count)` (at most index 7). COUNT: the sound, the shout and
    /// `damage.get(0)`. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            GLARE => {
                play_sfx(g);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Shout));
                let p = weak_power::new(Creature::Player, 1, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            IT_IS_TIME => {
                play_sfx(g);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Shout));
                let mut index = 1 - Self::f(g, m).count;
                if index > 7 {
                    index = 7;
                }
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove {
                        m,
                        idx: index as usize,
                    },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            COUNT => {
                play_sfx(g);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Shout));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `die()` (:142-145): `super.die()`, then the death sound (unseeded, display).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }

    /// `getMove(num)` (:148-169). At `count <= 1` the countdown keeps falling to -6 and every move
    /// is IT_IS_TIME for `startingDeathDmg - count * 5`; otherwise the countdown falls by one and
    /// the roll picks Glare or Count (13), never three of either in a row.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let f = Self::f(g, m);
        if f.count <= 1 {
            cov_leaf!(g, ID, LEAF_IT_IS_TIME);
            if Self::f(g, m).count > -6 {
                Self::f_mut(g, m).count -= 1;
            }
            let f = Self::f(g, m);
            let dmg = f.starting_death_dmg - f.count * 5;
            abstract_monster::set_move_dmg(g, m, IT_IS_TIME, Intent::Attack, dmg);
        } else {
            Self::f_mut(g, m).count -= 1;
            if num < 50 {
                if !abstract_monster::last_two_moves(g, m, GLARE) {
                    cov_leaf!(g, ID, LEAF_LT50_GLARE);
                    abstract_monster::set_move_named(g, m, GLARE, Intent::Debuff);
                } else {
                    cov_leaf!(g, ID, LEAF_LT50_COUNT_AFTER_GLARES);
                    abstract_monster::set_move_dmg(g, m, COUNT, Intent::Attack, 13);
                }
            } else if !abstract_monster::last_two_moves(g, m, COUNT) {
                cov_leaf!(g, ID, LEAF_GE50_COUNT);
                abstract_monster::set_move_dmg(g, m, COUNT, Intent::Attack, 13);
            } else {
                cov_leaf!(g, ID, LEAF_GE50_GLARE_AFTER_COUNTS);
                abstract_monster::set_move_named(g, m, GLARE, Intent::Debuff);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Giant Head combat at its first decision (the pre-battle actions have run).
    fn head(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(7, EncounterId::GiantHead);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// Java-cited (J:monsters/beyond/GiantHead.java:44-81): ELITE, the A3/A8/A18 values, the eight
    /// DamageInfos, Slow at 0 after the pre-battle action, and the countdown's start (5, or 4
    /// from A18) minus the first roll's decrement.
    #[test]
    fn constructor_and_pre_battle() {
        for (asc, hp, sdd, count) in [
            (0, 500, 30, 4),
            (3, 500, 40, 4),
            (8, 520, 40, 4),
            (18, 520, 40, 3),
        ] {
            let (g, r) = head(asc);
            let mo = g.mons.get(r);
            assert_eq!(
                (mo.id, mo.ty, mo.c.max_hp),
                (ID, EnemyType::Elite, hp),
                "A{asc}"
            );
            let bases: Vec<i32> = mo.damage.iter().map(|d| d.base).collect();
            assert_eq!(
                bases,
                vec![
                    13,
                    sdd,
                    sdd + 5,
                    sdd + 10,
                    sdd + 15,
                    sdd + 20,
                    sdd + 25,
                    sdd + 30
                ]
            );
            let f = GiantHead::f(&g, r);
            assert_eq!((f.starting_death_dmg, f.count), (sdd, count), "A{asc}");
            let me = Creature::Monster(r);
            assert!(crate::creature::has_power(&g, me, PowerId::Slow));
            let p = g.core(me).powers[0];
            assert_eq!(g.powers[p].amount, 0);
        }
    }

    /// :148-169: the countdown reaches IT_IS_TIME at `count <= 1` and keeps growing the damage
    /// until -6 (`damage.get(7)`); before that, no three Glares or Counts in a row.
    #[test]
    fn get_move_leaves() {
        let (mut g, m) = head(0);
        g.mons.get_mut(m).move_history.clear();
        GiantHead::f_mut(&mut g, m).count = 5;
        GiantHead::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, GLARE);
        GiantHead::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, GLARE);
        GiantHead::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, COUNT);
        GiantHead::get_move(&mut g, m, 90);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, COUNT);
        assert_eq!(GiantHead::f(&g, m).count, 1);
        // count 1: IT_IS_TIME for 30 - 0 * 5, then rising by 5 a turn to 60 and no further.
        let mut expect = Vec::new();
        for _ in 0..9 {
            GiantHead::get_move(&mut g, m, 50);
            let mv = g.mons.get(m).move_.unwrap();
            assert_eq!(mv.next_move, IT_IS_TIME);
            expect.push(mv.base_damage);
        }
        assert_eq!(expect, vec![30, 35, 40, 45, 50, 55, 60, 60, 60]);
        assert_eq!(GiantHead::f(&g, m).count, -6);
    }
}
