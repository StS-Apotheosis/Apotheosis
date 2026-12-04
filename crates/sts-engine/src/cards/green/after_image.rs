//! Java: com/megacrit/cardcrawl/cards/green/AfterImage.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::after_image_power;

/// `AfterImage`.
pub struct AfterImage;

/// The generated id the class registers under (`CardId::AfterImage`).
pub const ID: CardId = CardId::AfterImage;

// `new AfterImage()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for AfterImage {
    /// Everything it creates (ApplyPowerAction, AfterImagePower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let power = after_image_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), power, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:35-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.is_innate = true;
            // :39-40 rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
