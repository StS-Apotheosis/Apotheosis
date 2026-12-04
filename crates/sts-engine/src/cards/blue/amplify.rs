//! Java: com/megacrit/cardcrawl/cards/blue/Amplify.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::amplify_power;

/// `Amplify`.
pub struct Amplify;

/// The generated id the class registers under (`CardId::Amplify`).
pub const ID: CardId = CardId::Amplify;

// `new Amplify()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Amplify {
    /// Everything it creates (ApplyPowerAction, AmplifyPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :33, `new AmplifyPower(p, this.magicNumber)`
        let magic = g.cards[c].magic;
        let pw = amplify_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:37-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // rawDescription, initializeDescription: text only
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
