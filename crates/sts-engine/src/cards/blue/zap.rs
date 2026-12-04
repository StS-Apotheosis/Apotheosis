//! Java: com/megacrit/cardcrawl/cards/blue/Zap.java

use crate::actions::Action;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;
use crate::orbs;

/// `Zap`.
pub struct Zap;

/// The generated id the class registers under (`CardId::Zap`).
pub const ID: CardId = CardId::Zap;

// `new Zap()` (:15-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Zap {
    /// Ported in full (the multi-character port's S10 orb unit). The
    /// constructor's `showEvokeValue` and `showEvokeOrbCount` are display.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-38).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        for _ in 0..g.cards[c].magic {
            // `new Lightning()` is built here, with the Focus of now; the action holds it.
            let orb = orbs::new(g, OrbId::Lightning);
            add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
        }
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
