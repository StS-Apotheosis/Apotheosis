//! Java: com/megacrit/cardcrawl/monsters/city/Snecko.java (M5 track MC).
//!
//! The A2 damage, A7 HP and A17 Weak on TAIL are ported literally and verified by lockstep at A0
//! and A20 (the spec's `ascension`).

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
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{confusion_power, vulnerable_power, weak_power};

/// `Snecko`.
pub struct Snecko;

/// The generated id the class registers under (`MonsterId::Snecko`).
pub const ID: MonsterId = MonsterId::Snecko;

crate::java_fields! {
    /// J:monsters/city/Snecko.java:41-48
    pub struct Fields {
        bite_dmg: i32 = "biteDmg",
        tail_dmg: i32 = "tailDmg",
        first_turn: bool = "firstTurn",
    }
}

/// `GLARE` (:34).
pub const GLARE: i8 = 1;
/// `BITE` (:35).
pub const BITE: i8 = 2;
/// `TAIL` (:36).
pub const TAIL: i8 = 3;

const LEAF_FIRST_TURN_GLARE: usize = 0;
const LEAF_LT40_TAIL: usize = 1;
const LEAF_GE40_TAIL_AFTER_TWO_BITES: usize = 2;
const LEAF_GE40_BITE: usize = 3;

/// `new Snecko()` (:50-52): `this(0.0F, 0.0F)`.
pub fn new(g: &mut Game) -> MonRef {
    new_2(g, 0.0, 0.0)
}

/// `new Snecko(x, y)` (:54-77); the monster joins the current group. `super(…, 120, …)`; one
/// `monsterHpRng` draw (`setHp`).
pub fn new_2(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:41-48) run after `super(...)`, before the body: `firstTurn =
    // true`; the damage fields have none.
    let ai = MonsterAi::Snecko(Fields {
        bite_dmg: 0,
        tail_dmg: 0,
        first_turn: true,
    });
    g.mons.push_new(r, ID, 120, x, ai);
    // loadAnimation, the Idle track's MathUtils.random() time, the mix and time scale: cosmetic
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 120, 125);
    } else {
        abstract_monster::set_hp(g, r, 114, 120);
    }
    let (bite_dmg, tail_dmg) = if g.ascension_level >= 2 {
        (18, 10)
    } else {
        (15, 8)
    };
    let f = Snecko::f_mut(g, r);
    f.bite_dmg = bite_dmg;
    f.tail_dmg = tail_dmg;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), bite_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), tail_dmg));
    r
}

impl MonsterClass for Snecko {
    /// Everything the class creates (ConfusionPower, VulnerablePower, WeakPower,
    /// ChangeStateAction, DamageAction, ApplyPowerAction, SFXAction, RollMoveAction, the VFX,
    /// FastShake, Wait and fast-attack placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("GLARE", GLARE), ("BITE", BITE), ("TAIL", TAIL)];

    /// The A0 `getMove` leaves, in source order (:143-156).
    const AI_LEAVES: &'static [&'static str] = &[
        "first_turn_glare",
        "lt40_tail",
        "ge40_tail_after_two_bites",
        "ge40_bite",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing inside and reads the history and `firstTurn`, which only it
    /// writes, on a roll that is certain (the opening GLARE). `takeTurn` changes no field it
    /// reads and always queues the roll: the default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:80-118). GLARE: the "ATTACK" state, an SFXAction, the IntimidateEffect
    /// VFXAction and the player's FastShake (placeholders), then Confusion on the player (the
    /// three-argument form: stack amount = the power's -1). BITE: the "ATTACK_2" state, a Wait,
    /// the BiteEffect VFXAction (its position from the unseeded `MathUtils.random`: display) and
    /// a DamageAction with `damage.get(0)`. TAIL: the fast attack, a DamageAction with
    /// `damage.get(1)`, at A17 Weak 2, then Vulnerable 2. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            GLARE => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::FastShake));
                let p = confusion_power::new(Creature::Player);
                let stack = p.amount;
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, stack);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            BITE => {
                add_to_bottom(
                    g,
                    Action::ChangeState(ChangeStateAction::new(m, "ATTACK_2")),
                );
                // WaitAction(0.3F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            TAIL => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                if g.ascension_level >= 17 {
                    let p = weak_power::new(Creature::Player, 2, true);
                    let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                    add_to_bottom(g, Action::ApplyPower(a));
                }
                let p = vulnerable_power::new(g, Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(stateName)` (:121-131): "ATTACK" and "ATTACK_2" play animations only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:134-140): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `getMove(num)` (:143-156). The first roll is GLARE whatever `num` (drawn by `rollMove`
    /// all the same); then TAIL below 40, else BITE unless the last two moves were BITE.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let bite_base = g.mons.get(m).damage[0].base;
        let tail_base = g.mons.get(m).damage[1].base;
        if Self::f(g, m).first_turn {
            Self::f_mut(g, m).first_turn = false;
            cov_leaf!(g, ID, LEAF_FIRST_TURN_GLARE);
            // setMove(MOVES[0], 1, STRONG_DEBUFF): the move name is display text.
            abstract_monster::set_move_named(g, m, GLARE, Intent::StrongDebuff);
        } else if num < 40 {
            cov_leaf!(g, ID, LEAF_LT40_TAIL);
            abstract_monster::set_move_dmg(g, m, TAIL, Intent::AttackDebuff, tail_base);
        } else if abstract_monster::last_two_moves(g, m, BITE) {
            cov_leaf!(g, ID, LEAF_GE40_TAIL_AFTER_TWO_BITES);
            abstract_monster::set_move_dmg(g, m, TAIL, Intent::AttackDebuff, tail_base);
        } else {
            cov_leaf!(g, ID, LEAF_GE40_BITE);
            abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite_base);
        }
    }

    /// `die()` (:159-162): `super.die()`, then the death sound (cosmetic).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Snecko combat at its first decision.
    fn snecko(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::Snecko);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// Java-cited (J:monsters/city/Snecko.java:54-77): the A0/A2/A7 values; the first move is
    /// GLARE.
    #[test]
    fn constructor_by_ascension() {
        for (asc, hp, dmg) in [
            (0, 114..=120, (15, 8)),
            (2, 114..=120, (18, 10)),
            (7, 120..=125, (18, 10)),
        ] {
            let (g, r) = snecko(asc);
            let mo = g.mons.get(r);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!((mo.damage[0].base, mo.damage[1].base), dmg, "A{asc}");
            assert_eq!(mo.next_move, GLARE);
            assert!(!Snecko::f(&g, r).first_turn);
        }
    }

    /// :143-156: TAIL below 40, BITE at 40 and up, but not three times in a row.
    #[test]
    fn get_move_leaves() {
        let (mut g, m) = snecko(0);
        Snecko::get_move(&mut g, m, 39);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, TAIL);
        Snecko::get_move(&mut g, m, 40);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, BITE);
        Snecko::get_move(&mut g, m, 99);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, BITE);
        Snecko::get_move(&mut g, m, 99);
        let mv = g.mons.get(m).move_.unwrap();
        assert_eq!(
            (mv.next_move, mv.intent, mv.base_damage),
            (TAIL, Intent::AttackDebuff, 8)
        );
    }
}
