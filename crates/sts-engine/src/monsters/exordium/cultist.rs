//! Java: com/megacrit/cardcrawl/monsters/exordium/Cultist.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::ritual_power;

/// `Cultist`.
pub struct Cultist;

/// The generated id the class registers under (`MonsterId::Cultist`).
pub const ID: MonsterId = MonsterId::Cultist;

crate::java_fields! {
    /// J:monsters/exordium/Cultist.java:28-33. `talky` is set from FAST_MODE in the constructor
    /// (:64-66) and `saidPower` is only set when talky (:88-92).
    pub struct Fields {
        first_move: bool = "firstMove",
        said_power: bool = "saidPower" [fast_dependent],
        ritual_amount: i32 = "ritualAmount",
        talky: bool = "talky" [fast_dependent],
    }
}

const DARK_STRIKE: i8 = 1;
const INCANTATION: i8 = 3;

/// `new Cultist(x, y, talk)` (:35-56); the monster joins the current group.
/// `talky` is false under the pinned FAST_MODE (:50-52).
pub fn new(g: &mut Game, x: f32, _y: f32, _talk: bool) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Cultist(Fields {
        first_move: true,
        said_power: false,
        ritual_amount: 0,
        talky: true,
    });
    g.mons.push_new(r, ID, 54, x, ai);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 50, 56);
    } else {
        abstract_monster::set_hp(g, r, 48, 54);
    }
    // dialogX/Y: display
    let ritual = if g.ascension_level >= 2 { 4 } else { 3 };
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), 6));
    mo.ai = MonsterAi::Cultist(Fields {
        first_move: true,
        said_power: false,
        ritual_amount: ritual,
        // talky = talk; then FAST_MODE → false
        talky: false,
    });
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

impl MonsterClass for Cultist {
    /// Ported in full (M0).
    const PORTED: bool = true;
    type Fields = Fields;
    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a move,
    /// it draws nothing, and `takeTurn` changes no field it reads and always queues the roll: the
    /// default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:62-88).
    fn take_turn(g: &mut Game, m: MonRef) {
        let next_move = g.mons.get(m).next_move;
        match next_move {
            DARK_STRIKE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            INCANTATION => {
                // `MathUtils.random(1, 10)` (unseeded) feeds only the talky branch; talky is false.
                let ritual_amount = Self::f(g, m).ritual_amount;
                debug_assert!(!Self::f(g, m).talky);
                let me = Creature::Monster(m);
                let amt = if g.ascension_level >= 17 {
                    ritual_amount + 1
                } else {
                    ritual_amount
                };
                let p = ritual_power::new(me, amt, false);
                let amount = p.amount;
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:114-122).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        if Self::f(g, m).first_move {
            Self::f_mut(g, m).first_move = false;
            abstract_monster::set_move_named(g, m, INCANTATION, Intent::Buff);
        } else {
            let base = g.mons.get(m).damage[0].base;
            abstract_monster::set_move_dmg(g, m, DARK_STRIKE, Intent::Attack, base);
        }
    }
}
