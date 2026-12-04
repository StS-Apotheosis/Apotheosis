//! Java: com/megacrit/cardcrawl/cards/blue/HelloWorld.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::hello_power;

/// `HelloWorld`.
pub struct HelloWorld;

/// The generated id the class registers under (`CardId::HelloWorld`).
pub const ID: CardId = CardId::HelloWorld;

// `new HelloWorld()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for HelloWorld {
    /// Everything it creates (HelloPower, ApplyPowerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // :31, `new ApplyPowerAction(p, p, new HelloPower(p, 1), 1)`.
        let p = Creature::Player;
        let pw = hello_power::new(p, 1);
        let a = ApplyPowerAction::new(g, Some(p), Some(p), pw, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:35-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.is_innate = true;
            // rawDescription = UPGRADE_DESCRIPTION; initializeDescription(): text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
