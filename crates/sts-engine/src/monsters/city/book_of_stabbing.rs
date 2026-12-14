//! Java: com/megacrit/cardcrawl/monsters/city/BookOfStabbing.java (M5's first slice).
//!
//! The A3 damage, A8 HP and A18 extra stab (a BIG_STAB raises `stabCount` too) are ported
//! literally and verified by lockstep at A0 and A20 (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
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
use crate::powers::painful_stabs_power;

/// `BookOfStabbing`.
pub struct BookOfStabbing;

/// The generated id the class registers under (`MonsterId::BookOfStabbing`).
pub const ID: MonsterId = MonsterId::BookOfStabbing;

crate::java_fields! {
    /// J:monsters/city/BookOfStabbing.java:34-38
    pub struct Fields {
        stab_dmg: i32 = "stabDmg",
        big_stab_dmg: i32 = "bigStabDmg",
        stab_count: i32 = "stabCount",
    }
}

/// `STAB` (:36).
pub const STAB: i8 = 1;
/// `BIG_STAB` (:37).
pub const BIG_STAB: i8 = 2;

const LEAF_LT15_STAB_AFTER_BIG_STAB: usize = 0;
const LEAF_LT15_BIG_STAB: usize = 1;
const LEAF_GE15_BIG_STAB_AFTER_TWO_STABS: usize = 2;
const LEAF_GE15_STAB: usize = 3;

/// `new BookOfStabbing()` (:40-66); the monster joins the current group. `super(…, 164, …,
/// offsetX 0.0F, offsetY 5.0F)`; one `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:34-38) run after `super(...)`, before the body: `stabCount = 1`;
    // the damage fields have none.
    let ai = MonsterAi::BookOfStabbing(Fields {
        stab_dmg: 0,
        big_stab_dmg: 0,
        stab_count: 1,
    });
    g.mons.push_new(r, ID, 164, 0.0, ai);
    // loadAnimation, the Idle track's MathUtils.random() time, the mix and time scale: cosmetic
    g.mons.get_mut(r).ty = EnemyType::Elite;
    // dialogX/Y: text position
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 168, 172);
    } else {
        abstract_monster::set_hp(g, r, 160, 164);
    }
    let (stab_dmg, big_stab_dmg) = if g.ascension_level >= 3 {
        (7, 24)
    } else {
        (6, 21)
    };
    let f = BookOfStabbing::f_mut(g, r);
    f.stab_dmg = stab_dmg;
    f.big_stab_dmg = big_stab_dmg;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), stab_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), big_stab_dmg));
    r
}

/// `setMove(1, ATTACK, damage.get(0).base, stabCount, true)` (:123, :137), after the caller has
/// raised `stabCount`.
fn set_stab(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[0].base;
    let count = BookOfStabbing::f(g, m).stab_count;
    abstract_monster::set_move(g, m, STAB, Intent::Attack, base, count, true);
}

/// `setMove(2, ATTACK, damage.get(1).base)`, then A18's `stabCount++` (:125-128, :131-134).
fn set_big_stab(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[1].base;
    abstract_monster::set_move_dmg(g, m, BIG_STAB, Intent::Attack, base);
    if g.ascension_level >= 18 {
        BookOfStabbing::f_mut(g, m).stab_count += 1;
    }
}

impl MonsterClass for BookOfStabbing {
    /// Everything the class creates (PainfulStabsPower and its Wounds, ChangeStateAction,
    /// DamageAction, ApplyPowerAction, SFXAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("STAB", STAB), ("BIG_STAB", BIG_STAB)];

    /// The A0 `getMove` leaves, in source order (:120-138; A18 changes only `stabCount` inside
    /// the BIG_STAB leaves).
    const AI_LEAVES: &'static [&'static str] = &[
        "lt15_stab_after_big_stab",
        "lt15_big_stab",
        "ge15_big_stab_after_two_stabs",
        "ge15_stab",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing inside and reads the history and `stabCount`, which only it
    /// writes, **by path** (a STAB counts one up and carries the count as its hits; a BIG_STAB
    /// counts up from A18 only). `takeTurn` reads the count, changes nothing and always queues
    /// the roll: the default `script_after`. Under Runic Dome the outcomes of a belief hold
    /// different counts, which `move_dist::as_if` swaps whole: right here, since nothing else
    /// writes the class's fields. `stabCount` is private but follows from the executed moves.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:69-71): `ApplyPowerAction(this, this, new PainfulStabsPower(this))`,
    /// the three-argument form (stack amount = the power's amount, -1).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = painful_stabs_power::new(me);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:74-94). STAB: the "ATTACK" state, a Wait, then `stabCount` times an
    /// SFXAction (its key from the unseeded `MathUtils.random(0, 3)`) and a DamageAction with
    /// `damage.get(0)`. BIG_STAB: the "ATTACK_2" state, a Wait and one DamageAction with
    /// `damage.get(1)`. Then the RollMoveAction. The DamageActions' `superFast`/`muteSfx`
    /// arguments are display (oracle_gate's UNDECLARED_ALLOWED).
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            STAB => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                // WaitAction(0.5F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                // :80 the loop bound is read once per iteration; nothing in the body changes it.
                let mut i = 0;
                while i < Self::f(g, m).stab_count {
                    add_to_bottom(g, Action::Sfx(SfxAction::new()));
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 0 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                    i += 1;
                }
            }
            BIG_STAB => {
                add_to_bottom(
                    g,
                    Action::ChangeState(ChangeStateAction::new(m, "ATTACK_2")),
                );
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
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

    /// `changeState(stateName)` (:97-107): "ATTACK" and "ATTACK_2" play animations only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:110-116): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `getMove(num)` (:119-139). The first roll (empty history) is BIG_STAB below 15, else
    /// a STAB of 2.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if num < 15 {
            if abstract_monster::last_move(g, m, BIG_STAB) {
                cov_leaf!(g, ID, LEAF_LT15_STAB_AFTER_BIG_STAB);
                Self::f_mut(g, m).stab_count += 1;
                set_stab(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_LT15_BIG_STAB);
                set_big_stab(g, m);
            }
        } else if abstract_monster::last_two_moves(g, m, STAB) {
            cov_leaf!(g, ID, LEAF_GE15_BIG_STAB_AFTER_TWO_STABS);
            set_big_stab(g, m);
        } else {
            cov_leaf!(g, ID, LEAF_GE15_STAB);
            Self::f_mut(g, m).stab_count += 1;
            set_stab(g, m);
        }
    }

    /// `die()` (:142-145): `super.die()`, then the death sound (cosmetic).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn book(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::BookOfStabbing);
        spec.ascension = ascension;
        let g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// Java-cited (J:monsters/city/BookOfStabbing.java:40-66): the A0/A3/A8 values, ELITE.
    #[test]
    fn constructor_by_ascension() {
        for (asc, hp, dmg) in [
            (0, 160..=164, (6, 21)),
            (3, 160..=164, (7, 24)),
            (8, 168..=172, (7, 24)),
        ] {
            let (g, r) = book(asc);
            let mo = g.mons.get(r);
            assert_eq!(mo.ty, EnemyType::Elite);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!((mo.damage[0].base, mo.damage[1].base), dmg, "A{asc}");
            let f = BookOfStabbing::f(&g, r);
            assert_eq!((f.stab_dmg, f.big_stab_dmg), dmg);
        }
    }

    /// :119-139: the four leaves, and A18's extra `stabCount` on a BIG_STAB.
    #[test]
    fn get_move_leaves() {
        for asc in [0, 18] {
            let (mut g, m) = book(asc);
            g.mons.get_mut(m).move_history.clear();
            BookOfStabbing::f_mut(&mut g, m).stab_count = 1;
            // Below 15 with no BIG_STAB last: BIG_STAB (+1 at A18).
            BookOfStabbing::get_move(&mut g, m, 3);
            let extra = if asc >= 18 { 1 } else { 0 };
            assert_eq!(g.mons.get(m).move_.unwrap().next_move, BIG_STAB);
            assert_eq!(BookOfStabbing::f(&g, m).stab_count, 1 + extra);
            // Below 15 after a BIG_STAB: STAB with one more stab.
            BookOfStabbing::get_move(&mut g, m, 3);
            let mv = g.mons.get(m).move_.unwrap();
            assert_eq!((mv.next_move, mv.multiplier), (STAB, 2 + extra));
            assert!(mv.is_multi_damage);
            // 15 and up: STAB again, then BIG_STAB after two STABs.
            BookOfStabbing::get_move(&mut g, m, 50);
            assert_eq!(g.mons.get(m).move_.unwrap().multiplier, 3 + extra);
            BookOfStabbing::get_move(&mut g, m, 50);
            assert_eq!(g.mons.get(m).move_.unwrap().next_move, BIG_STAB);
            assert_eq!(BookOfStabbing::f(&g, m).stab_count, 3 + 2 * extra);
        }
    }
}
