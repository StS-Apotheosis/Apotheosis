//! Java: com/megacrit/cardcrawl/relics/MedicalKit.java
//!
//! Its other effect is a core site: a status is playable with the relic
//! (`AbstractCard.canUse`, J:cards/AbstractCard.java:946; `abstract_card::can_use_base`).

use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `MedicalKit`.
pub struct MedicalKit;

/// The generated id the class registers under (`RelicId::MedicalKit`).
pub const ID: RelicId = RelicId::MedicalKit;

// `new MedicalKit()` (:10-12): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for MedicalKit {
    /// It creates nothing.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:25-31): a played status exhausts, through the card's
    /// `exhaust` and the action's `exhaustCard` (the action is under construction).
    fn on_use_card(g: &mut Game, _i: usize, card: CardRef, action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Status {
            // getRelic("Medical Kit").flash(): cosmetic
            g.cards[card].exhaust = true;
            action.exhaust_card = true;
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:20-22): the constructor (`new`)
}
