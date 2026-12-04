//! Java: com/megacrit/cardcrawl/cards/curses/Necronomicurse.java — unplayable (cost -2); when it
//! is exhausted, a fresh copy comes back to the hand.

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Necronomicurse`.
pub struct Necronomicurse;

/// The generated id the class registers under (`CardId::Necronomicurse`).
pub const ID: CardId = CardId::Necronomicurse;

// `new Necronomicurse()` (:17-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Necronomicurse {
    /// Everything it creates (MakeTempCardInHandAction, its own copy) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-33): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `triggerOnExhaust()` (:45-51): `addToBot(new MakeTempCardInHandAction(this.makeCopy()))`
    /// (amount 1). The Necronomicon check only flashes the relic (cosmetic).
    fn trigger_on_exhaust(g: &mut Game, c: CardRef) {
        let copy = abstract_card::make_copy_in(g, abstract_card::CardAt::Arena(c));
        let copy = g.cards.push(copy);
        let a = MakeTempCardInHandAction::new(g, copy, 1);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
    }

    /// `upgrade()` (:54-55): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:58-60): the constructor (`new`)
    //   onRemoveFromMasterDeck (:36-42): M3 (removing it from the master deck, out of combat,
    //     plays a NecronomicurseEffect that puts a new copy back in the deck)
}
