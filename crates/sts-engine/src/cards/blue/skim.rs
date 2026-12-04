//! Java: com/megacrit/cardcrawl/cards/blue/Skim.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Skim`.
pub struct Skim;

/// The generated id the class registers under (`CardId::Skim`).
pub const ID: CardId = CardId::Skim;

// `new Skim()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Skim {
    /// Everything it creates (DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        // :32, `new DrawCardAction(p, magicNumber)`: endTurnDraw false
        let a = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
