//! Java: com/megacrit/cardcrawl/monsters/exordium/SpikeSlime_S.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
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

/// `SpikeSlimeS`.
pub struct SpikeSlimeS;

/// The generated id the class registers under (`MonsterId::SpikeSlimeS`).
pub const ID: MonsterId = MonsterId::SpikeSlimeS;

/// `TACKLE` (:29).
pub const TACKLE: i8 = 1;

/// `new SpikeSlime_S(x, y, poisonAmount)` (:31-53); the monster joins the current group.
pub fn new(g: &mut Game, x: f32, _y: f32, poison_amount: i32) -> MonRef {
    let r = g.mons.alloc_ref();
    g.mons
        .push_new(r, ID, 14, x, MonsterAi::SpikeSlimeS(NoFields {}));
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 11, 15);
    } else {
        abstract_monster::set_hp(g, r, 10, 14);
    }
    let dmg = if g.ascension_level >= 2 { 6 } else { 5 };
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), dmg));
    if poison_amount >= 1 {
        // `this.powers.add(new PoisonPower(this, this, poisonAmount))`: unreachable, every Java
        // caller passes 0 (PoisonPower's module docs), and PoisonPower is ported but not flipped.
        crate::content_missing(g, "SpikeSlime_S with poison (PoisonPower)");
    }
    // loadAnimation, MathUtils.random() animation time, SlimeAnimListener: cosmetic
    r
}

impl MonsterClass for SpikeSlimeS {
    /// Everything it creates (DamageAction,
    /// RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// The class's move constants by Java name (a test checks them against
    /// `generated::monsters::MOVES`).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("TACKLE", TACKLE)];

    /// The A0 getMove leaves `cov_leaf!` indexes (M1 plan Decision 16): the one `setMove` (:68).
    const AI_LEAVES: &'static [&'static str] = &["TACKLE"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (always TACKLE, no draw but the roll's); `takeTurn` queues the roll after it: the
    /// default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:56-64): a fast attack placeholder (not the slow one of the other slimes).
    fn take_turn(g: &mut Game, m: MonRef) {
        if g.mons.get(m).next_move == TACKLE {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
            let a = DamageAction::new(
                g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx: 0 },
            );
            add_to_bottom(g, Action::Damage(a));
            add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
        }
    }

    /// `getMove(num)` (:67-69): always TACKLE; the only draw is `rollMove`'s `random(99)`.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        let base = g.mons.get(m).damage[0].base;
        abstract_monster::set_move_dmg(g, m, TACKLE, Intent::Attack, base);
    }
}
