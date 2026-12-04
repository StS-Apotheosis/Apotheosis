//! Java: com/megacrit/cardcrawl/relics/Duality.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::powers::{dexterity_power, lose_dexterity_power};
use crate::relics::RelicClass;

/// `Duality`.
pub struct Duality;

/// The generated id the class registers under (`RelicId::Yang`).
pub const ID: RelicId = RelicId::Yang;

// `new Duality()` (:15-17): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Duality {
    /// Everything it creates (RelicAboveCreatureAction, ApplyPowerAction, DexterityPower,
    /// LoseDexterityPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:25-33).
    fn on_use_card(g: &mut Game, _i: usize, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack {
            // flash: cosmetic
            let p = Some(Creature::Player);
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let d = dexterity_power::new(Creature::Player, 1);
            let a = ApplyPowerAction::new(g, p, p, d, 1);
            add_to_bottom(g, Action::ApplyPower(a));
            let l = lose_dexterity_power::new(Creature::Player, 1);
            let a = ApplyPowerAction::new(g, p, p, l, 1);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   makeCopy (:36-38): the constructor (`new`)
}
