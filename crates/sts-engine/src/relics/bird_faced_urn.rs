//! Java: com/megacrit/cardcrawl/relics/BirdFacedUrn.java

use crate::actions::Action;
use crate::actions::common::heal_action::HealAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `BirdFacedUrn`.
pub struct BirdFacedUrn;

/// The generated id the class registers under (`RelicId::BirdFacedUrn`).
pub const ID: RelicId = RelicId::BirdFacedUrn;

// `new BirdFacedUrn()` (:13-15): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for BirdFacedUrn {
    /// Everything it creates (HealAction, RelicAboveCreatureAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:23-29): both to the top, so the placeholder runs first.
    fn on_use_card(g: &mut Game, _i: usize, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Power {
            // flash: cosmetic
            let p = Some(Creature::Player);
            add_to_top(g, Action::Heal(HealAction::new(p, p, 2)));
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:32-34): the constructor (`new`)
}
