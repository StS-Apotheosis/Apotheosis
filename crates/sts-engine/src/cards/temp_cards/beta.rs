//! Java: com/megacrit/cardcrawl/cards/tempCards/Beta.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Beta`.
pub struct Beta;

/// The generated id the class registers under (`CardId::Beta`).
pub const ID: CardId = CardId::Beta;

// `new Beta()` (:14-28): the constructor's values come from the jar dump (`CardDef`).
// `cardsToPreview = new Omega()` (:26) is display; `use` builds its own Omega from it.

impl CardClass for Beta {
    /// Everything it creates (MakeTempCardInDrawPileAction, Omega) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33): `cardsToPreview.makeStatEquivalentCopy()` (a fresh `new Omega()`),
    /// shuffled into the draw pile at a random spot.
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let mut preview = abstract_card::make_copy(CardId::Omega, &mut g.ids);
        let copy = abstract_card::make_stat_equivalent_copy_in(
            g,
            abstract_card::CardAt::Value(&mut preview),
        );
        let card = g.cards.push(copy);
        let a = MakeTempCardInDrawPileAction::new4(card, 1, true, true);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
