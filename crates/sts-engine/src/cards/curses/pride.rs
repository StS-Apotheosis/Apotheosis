//! Java: com/megacrit/cardcrawl/cards/curses/Pride.java — a playable curse (cost 1, exhaust,
//! innate): at the end of the player's turn in the hand it puts a copy of itself on top of the
//! draw pile.

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Pride`.
pub struct Pride;

/// The generated id the class registers under (`CardId::Pride`).
pub const ID: CardId = CardId::Pride;

// `new Pride()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Pride {
    /// Everything it creates (MakeTempCardInDrawPileAction and its
    /// ShowCardAndAddToDrawPileEffect, its own copies) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-32): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `triggerOnEndOfTurnForPlayingCard()` (:35-37): a stat-equivalent copy of itself on top of
    /// the draw pile (`randomSpot` false, `autoPosition` true), at the bottom of the queue.
    fn trigger_on_end_of_turn_for_playing_card(g: &mut Game, c: CardRef) {
        let copy = abstract_card::make_stat_equivalent_copy_in(g, abstract_card::CardAt::Arena(c));
        let copy = g.cards.push(copy);
        let a = MakeTempCardInDrawPileAction::new4(copy, 1, false, true);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
    }

    /// `upgrade()` (:40-41): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
