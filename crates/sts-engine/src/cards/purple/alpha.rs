//! Java: com/megacrit/cardcrawl/cards/purple/Alpha.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Alpha`.
pub struct Alpha;

/// The generated id the class registers under (`CardId::Alpha`).
pub const ID: CardId = CardId::Alpha;

// `new Alpha()` (:15-29): the constructor's values come from the jar dump (`CardDef`).
// `cardsToPreview = new Beta()` (:27) is display; `use` builds its own Beta from it.

impl CardClass for Alpha {
    /// Everything it creates (MakeTempCardInDrawPileAction, Beta) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `cardsToPreview.makeStatEquivalentCopy()` (the preview is a fresh
    /// `new Beta()`), shuffled into the draw pile at a random spot.
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let mut preview = abstract_card::make_copy(CardId::Beta, &mut g.ids);
        let copy = abstract_card::make_stat_equivalent_copy_in(
            g,
            abstract_card::CardAt::Value(&mut preview),
        );
        let card = g.cards.push(copy);
        let a = MakeTempCardInDrawPileAction::new4(card, 1, true, true);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
    }

    /// `upgrade()` (:42-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.is_innate = true;
            // :46-47 rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:37-39): the constructor (`new`)
}
