//! Java: com/megacrit/cardcrawl/monsters/exordium/SlaverBlue.java (M1 plan §5 TS-1).
//!
//! A2/A7/A17 branches are ported literally and verified by lockstep at every level (the spec's
//! `ascension`, since 2026-10-01).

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
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::weak_power;

/// `SlaverBlue`.
pub struct SlaverBlue;

/// The generated id the class registers under (`MonsterId::SlaverBlue`).
pub const ID: MonsterId = MonsterId::SlaverBlue;

crate::java_fields! {
    /// J:monsters/exordium/SlaverBlue.java:32-34
    pub struct Fields {
        stab_dmg: i32 = "stabDmg",
        rake_dmg: i32 = "rakeDmg",
        weak_amt: i32 = "weakAmt",
    }
}

/// `STAB` (:35).
pub const STAB: i8 = 1;
/// `RAKE` (:36).
pub const RAKE: i8 = 4;

const LEAF_STAB: usize = 0;
const LEAF_RAKE: usize = 1;
const LEAF_STAB_AFTER_TWO_RAKES: usize = 2;

/// `new SlaverBlue(x, y)` (:38-59); the monster joins the current group.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:32-34) run after `super(...)`, before the body.
    let ai = MonsterAi::SlaverBlue(Fields {
        stab_dmg: 12,
        rake_dmg: 7,
        weak_amt: 1,
    });
    g.mons.push_new(r, ID, 50, x, ai);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 48, 52);
    } else {
        abstract_monster::set_hp(g, r, 46, 50);
    }
    let (stab_dmg, rake_dmg) = if g.ascension_level >= 2 {
        (13, 8)
    } else {
        (12, 7)
    };
    let f = SlaverBlue::f_mut(g, r);
    f.stab_dmg = stab_dmg;
    f.rake_dmg = rake_dmg;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), stab_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), rake_dmg));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

impl MonsterClass for SlaverBlue {
    /// Everything the class creates (WeakPower,
    /// DamageAction, ApplyPowerAction, SFXAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (a test checks them against
    /// `generated::monsters::MOVES`).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("STAB", STAB), ("RAKE", RAKE)];

    /// The A0 getMove leaves `cov_leaf!` indexes (M1 plan Decision 16), in source order (:107-121;
    /// the A17 branch at :110-115 is not an A0 leaf).
    const AI_LEAVES: &'static [&'static str] = &["stab", "rake", "stab_after_two_rakes"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (no inner draw; the bands of `num`, `lastMove`/`lastTwoMoves`); `takeTurn` changes no
    /// field and always queues the roll: the default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:62-86).
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            STAB => {
                // playSfx (:88-95): `MathUtils.random(1)` (unseeded) picks the sound key only; one
                // SFXAction either way.
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            RAKE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                let amt = if g.ascension_level >= 17 {
                    Self::f(g, m).weak_amt + 1
                } else {
                    Self::f(g, m).weak_amt
                };
                let p = weak_power::new(Creature::Player, amt, true);
                let a = ApplyPowerAction::new(
                    g,
                    Some(Creature::Player),
                    Some(Creature::Monster(m)),
                    p,
                    amt,
                );
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:107-121).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let stab_base = g.mons.get(m).damage[0].base;
        let rake_base = g.mons.get(m).damage[1].base;
        if num >= 40 && !abstract_monster::last_two_moves(g, m, STAB) {
            cov_leaf!(g, ID, LEAF_STAB);
            abstract_monster::set_move_dmg(g, m, STAB, Intent::Attack, stab_base);
        } else if g.ascension_level >= 17 {
            if !abstract_monster::last_move(g, m, RAKE) {
                abstract_monster::set_move_dmg(g, m, RAKE, Intent::AttackDebuff, rake_base);
            } else {
                abstract_monster::set_move_dmg(g, m, STAB, Intent::Attack, stab_base);
            }
        } else if !abstract_monster::last_two_moves(g, m, RAKE) {
            cov_leaf!(g, ID, LEAF_RAKE);
            // setMove(MOVES[0], ...): the move name is display text.
            abstract_monster::set_move_dmg(g, m, RAKE, Intent::AttackDebuff, rake_base);
        } else {
            cov_leaf!(g, ID, LEAF_STAB_AFTER_TWO_RAKES);
            abstract_monster::set_move_dmg(g, m, STAB, Intent::Attack, stab_base);
        }
    }

    /// `die()` (:124-127): `super.die()`, then `playDeathSfx()` (an unseeded `MathUtils.random(1)`
    /// picking a sound): cosmetic.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}
