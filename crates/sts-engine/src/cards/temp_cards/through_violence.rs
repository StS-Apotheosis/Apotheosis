//! Java: com/megacrit/cardcrawl/cards/tempCards/ThroughViolence.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `ThroughViolence`.
pub struct ThroughViolence;

/// The generated id the class registers under (`CardId::ThroughViolence`).
pub const ID: CardId = CardId::ThroughViolence;

// `new ThroughViolence()` (:20-35): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ThroughViolence {
    /// Everything it creates (VFXAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:38-48).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // :40-44 VFXAction(ViolentAttackEffect, 0.4F or none): a queue slot
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:51-56).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 10);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:59-61): the constructor (`new`)
}
