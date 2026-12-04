//! Java: com/megacrit/cardcrawl/cards/colorless/Violence.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::draw_pile_to_hand_action::DrawPileToHandAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Violence`.
pub struct Violence;

/// The generated id the class registers under (`CardId::Violence`).
pub const ID: CardId = CardId::Violence;

// `new Violence()` (:14-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Violence {
    /// Ported in full (M3 track X): everything it creates (DrawPileToHandAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `DrawPileToHandAction(magicNumber, ATTACK)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let a = DrawPileToHandAction::new(magic, CardType::Attack);
        add_to_bottom(g, Action::DrawPileToHand(a));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
