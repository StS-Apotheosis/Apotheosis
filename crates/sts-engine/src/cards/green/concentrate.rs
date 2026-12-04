//! Java: com/megacrit/cardcrawl/cards/green/Concentrate.java

use crate::actions::Action;
use crate::actions::common::discard_action::DiscardAction;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Concentrate`.
pub struct Concentrate;

/// The generated id the class registers under (`CardId::Concentrate`).
pub const ID: CardId = CardId::Concentrate;

// `new Concentrate()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Concentrate {
    /// Everything it creates (DiscardAction, GainEnergyAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :33, `new DiscardAction(p, p, magicNumber, false)`: endTurn = false (:22-24)
        let magic = g.cards[c].magic;
        let a = DiscardAction::new(
            Creature::Player,
            Some(Creature::Player),
            magic,
            false,
            false,
        );
        add_to_bottom(g, Action::Discard(a));
        // :34
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(2)));
    }

    /// `upgrade()` (:38-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, -1);
            // initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
