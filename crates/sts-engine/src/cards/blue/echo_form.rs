//! Java: com/megacrit/cardcrawl/cards/blue/EchoForm.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::echo_power;

/// `EchoForm`.
pub struct EchoForm;

/// The generated id the class registers under (`CardId::EchoForm`).
pub const ID: CardId = CardId::EchoForm;

// `new EchoForm()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for EchoForm {
    /// Everything it creates (ApplyPowerAction, EchoPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let p = Creature::Player;
        let power = echo_power::new(p, 1);
        let a = ApplyPowerAction::new(g, Some(p), Some(p), power, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:36-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            card.is_ethereal = false;
            abstract_card::upgrade_name(card);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
