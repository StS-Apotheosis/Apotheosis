//! Java: com/megacrit/cardcrawl/cards/blue/Claw.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::gash_action::GashAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Claw`.
pub struct Claw;

/// The generated id the class registers under (`CardId::Gash`).
pub const ID: CardId = CardId::Gash;

// `new Claw()` (:20-35): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Claw {
    /// Everything it creates (VFXAction, DamageAction, GashAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:38-45).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // VFXAction(ClawEffect, 0.1F): a queue slot
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        // DamageType.NORMAL as written (not `damageTypeForTurn`); AttackEffect.NONE: cosmetic
        let info = DamageInfo::new(
            Some(Creature::Player),
            g.cards[c].damage,
            DamageType::Normal,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let magic = g.cards[c].magic;
        add_to_bottom(g, Action::Gash(GashAction::new(c, magic)));
    }

    /// `upgrade()` (:48-53).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:56-58): the constructor (`new`)
}
