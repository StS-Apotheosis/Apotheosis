//! Java: com/megacrit/cardcrawl/cards/colorless/Purity.java

use crate::actions::Action;
use crate::actions::common::exhaust_action::ExhaustAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Purity`.
pub struct Purity;

/// The generated id the class registers under (`CardId::Purity`).
pub const ID: CardId = CardId::Purity;

// `new Purity()` (:14-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Purity {
    /// Ported in full (M3 track X): everything it creates (ExhaustAction and its hand select) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `ExhaustAction(magicNumber, false, true, true)`: up to
    /// `magicNumber` hand cards, any number, zero included.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        add_to_bottom(
            g,
            Action::Exhaust(ExhaustAction::new(magic, false, true, true)),
        );
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
