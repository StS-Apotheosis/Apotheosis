//! Java: com/megacrit/cardcrawl/cards/colorless/Apparition.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::intangible_player_power;

/// `Apparition`.
pub struct Apparition;

/// The generated id the class registers under (`CardId::Ghostly`).
pub const ID: CardId = CardId::Ghostly;

// `new Apparition()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Apparition {
    /// Ported in full (M3 track X): everything it creates (ApplyPowerAction, IntangiblePlayerPower)
    /// is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `ApplyPowerAction(p, p, IntangiblePlayerPower(p, 1), 1)`.
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let pw = intangible_player_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, p, p, pw, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:37-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // rawDescription, initializeDescription: text
            card.is_ethereal = false;
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
