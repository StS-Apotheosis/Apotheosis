//! Java: com/megacrit/cardcrawl/monsters/exordium/AcidSlime_S.java
//!
//! The only slime whose `takeTurn` queues no `RollMoveAction`: it sets its next move directly
//! (:65, :70), so `getMove` (and its `aiRng` draws) runs only once, from `init()`'s `rollMove`.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::weak_power;
use crate::rng;
use crate::site;

/// `AcidSlimeS`.
pub struct AcidSlimeS;

/// The generated id the class registers under (`MonsterId::AcidSlimeS`).
pub const ID: MonsterId = MonsterId::AcidSlimeS;

/// `TACKLE` (:31).
pub const TACKLE: i8 = 1;
/// `DEBUFF` (:32).
pub const DEBUFF: i8 = 2;

/// `new AcidSlime_S(x, y, poisonAmount)` (:34-56); the monster joins the current group.
pub fn new(g: &mut Game, x: f32, _y: f32, poison_amount: i32) -> MonRef {
    let r = g.mons.alloc_ref();
    g.mons
        .push_new(r, ID, 12, x, MonsterAi::AcidSlimeS(NoFields {}));
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 9, 13);
    } else {
        abstract_monster::set_hp(g, r, 8, 12);
    }
    let dmg = if g.ascension_level >= 2 { 4 } else { 3 };
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), dmg));
    if poison_amount >= 1 {
        // `this.powers.add(new PoisonPower(this, this, poisonAmount))`: unreachable, every Java
        // caller passes 0 (PoisonPower's module docs), and PoisonPower is ported but not flipped.
        crate::content_missing(g, "AcidSlime_S with poison (PoisonPower)");
    }
    // loadAnimation, MathUtils.random() animation time, SlimeAnimListener: cosmetic
    r
}

impl MonsterClass for AcidSlimeS {
    /// Everything it creates (WeakPower through
    /// ApplyPowerAction, DamageAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// The class's move constants by Java name (a test checks them against
    /// `generated::monsters::MOVES`).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("TACKLE", TACKLE), ("DEBUFF", DEBUFF)];

    /// The A0 getMove leaves `cov_leaf!` indexes (M1 plan Decision 16): `aiRng.randomBoolean()`
    /// true or false (:82-86).
    const AI_LEAVES: &'static [&'static str] = &["bool_TACKLE", "notbool_DEBUFF"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll: a
    /// `randomBoolean()` below A17, DEBUFF at A17); every later move is `takeTurn`'s own set, at
    /// once and without a draw, alternating ([`AcidSlimeS::script_after`]). No trigger sets a
    /// move.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()` (:59-72), with their arguments.
    /// TACKLE: DEBUFF. DEBUFF: TACKLE.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            TACKLE => abstract_monster::set_move(g, m, DEBUFF, Intent::Debuff, -1, 0, false),
            DEBUFF => {
                let base = g.mons.get(m).damage[0].base;
                abstract_monster::set_move_dmg(g, m, TACKLE, Intent::Attack, base);
            }
            _ => {}
        }
    }

    /// `takeTurn()` (:59-72): no `RollMoveAction`; the next move is set directly.
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            TACKLE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                abstract_monster::set_move(g, m, DEBUFF, Intent::Debuff, -1, 0, false);
            }
            DEBUFF => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let me = Creature::Monster(m);
                let p = weak_power::new(Creature::Player, 1, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
                let base = g.mons.get(m).damage[0].base;
                abstract_monster::set_move_dmg(g, m, TACKLE, Intent::Attack, base);
            }
            _ => {}
        }
    }

    /// `getMove(num)` (:75-87). The A17 branch (`lastTwoMoves(1)`, no draw) is ported literally and
    /// verified by lockstep (the spec's `ascension`).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        let base = g.mons.get(m).damage[0].base;
        if g.ascension_level >= 17 {
            if abstract_monster::last_two_moves(g, m, TACKLE) {
                abstract_monster::set_move_dmg(g, m, TACKLE, Intent::Attack, base);
            } else {
                abstract_monster::set_move(g, m, DEBUFF, Intent::Debuff, -1, 0, false);
            }
        } else if rng!(g, AiRng.random_boolean(), site!("AcidSlime_S#getMove")) {
            cov_leaf!(g, ID, 0);
            abstract_monster::set_move_dmg(g, m, TACKLE, Intent::Attack, base);
        } else {
            cov_leaf!(g, ID, 1);
            abstract_monster::set_move(g, m, DEBUFF, Intent::Debuff, -1, 0, false);
        }
    }
}
