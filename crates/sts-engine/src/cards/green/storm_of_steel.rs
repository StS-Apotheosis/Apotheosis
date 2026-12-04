//! Java: com/megacrit/cardcrawl/cards/green/StormOfSteel.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::blade_fury_action::BladeFuryAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `StormOfSteel`.
pub struct StormOfSteel;

/// The generated id the class registers under (`CardId::StormOfSteel`).
pub const ID: CardId = CardId::StormOfSteel;

// `new StormOfSteel()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for StormOfSteel {
    /// Everything it creates (BladeFuryAction, MakeTempCardInHandAction, DiscardAction, Shiv) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let upgraded = g.cards[c].upgraded;
        add_to_bottom(g, Action::BladeFury(BladeFuryAction::new(upgraded)));
    }

    /// `upgrade()` (:41-48).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // :44, `cardsToPreview.upgrade()` and the description: the preview card is display
            // only (the engine keeps none; the Shiv the action makes is upgraded by its own flag).
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:36-38): the constructor (`new`)
}
