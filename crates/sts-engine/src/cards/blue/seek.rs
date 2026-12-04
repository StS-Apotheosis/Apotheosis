//! Java: com/megacrit/cardcrawl/cards/blue/Seek.java

use crate::actions::Action;
use crate::actions::common::better_draw_pile_to_hand_action::BetterDrawPileToHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Seek`.
pub struct Seek;

/// The generated id the class registers under (`CardId::Seek`).
pub const ID: CardId = CardId::Seek;

// `new Seek()` (:14-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Seek {
    /// Ported in full (S10b's leaf unit): BetterDrawPileToHandAction is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let n = g.cards[c].magic;
        let a = BetterDrawPileToHandAction::new_2(n); // :33
        add_to_bottom(g, Action::BetterDrawPileToHand(a));
    }

    /// `upgrade()` (:37-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card); // :39
            abstract_card::upgrade_magic_number(card, 1); // :40
            // :41-42 the description: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
