//! Java: com/megacrit/cardcrawl/cards/purple/Indignation.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::indignation_action::IndignationAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Indignation`.
pub struct Indignation;

/// The generated id the class registers under (`CardId::Indignation`).
pub const ID: CardId = CardId::Indignation;

// `new Indignation()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Indignation {
    /// Everything it creates (IndignationAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let a = IndignationAction::new(g.cards[c].magic);
        add_to_bottom(g, Action::Indignation(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
