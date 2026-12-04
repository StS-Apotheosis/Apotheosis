//! Java: com/megacrit/cardcrawl/cards/curses/Clumsy.java — the constructor's values (cost -2,
//! CURSE, NONE, ethereal) come from the jar dump (`CardDef`).

use crate::actions::Action;
use crate::actions::common::exhaust_specific_card_action::ExhaustSpecificCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::cards::abstract_card::CardClass;
use crate::cards::card_group::Pile;
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Clumsy`.
pub struct Clumsy;

/// The generated id the class registers under (`CardId::Clumsy`).
pub const ID: CardId = CardId::Clumsy;

impl CardClass for Clumsy {
    /// Ported in full (M2 T1b).
    const PORTED: bool = true;

    /// `use(p, m)` (:31-32): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `triggerOnEndOfPlayerTurn()` (:35-37): the base body without its `isEthereal` test.
    fn trigger_on_end_of_player_turn(g: &mut Game, c: CardRef) {
        let a = ExhaustSpecificCardAction::new(c, Pile::Hand);
        add_to_top(g, Action::ExhaustSpecificCard(a));
    }

    /// `upgrade()` (:40-41): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
