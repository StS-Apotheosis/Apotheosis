//! Java: com/megacrit/cardcrawl/cards/blue/Fusion.java

use crate::actions::Action;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;
use crate::orbs;

/// `Fusion`.
pub struct Fusion;

/// The generated id the class registers under (`CardId::Fusion`).
pub const ID: CardId = CardId::Fusion;

// `new Fusion()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Fusion {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:33-38).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        for _ in 0..g.cards[c].magic {
            let orb = orbs::new(g, OrbId::Plasma);
            add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
        }
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
