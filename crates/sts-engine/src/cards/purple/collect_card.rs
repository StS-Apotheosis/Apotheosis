//! Java: com/megacrit/cardcrawl/cards/purple/Collect.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::collect_action::CollectAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Collect`.
pub struct Collect;

/// The generated id the class registers under (`CardId::Collect`).
pub const ID: CardId = CardId::Collect;

// `new Collect()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Collect {
    /// Everything it creates (CollectAction, and through it CollectPower and Miracle) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let card = &g.cards[c];
        let a = CollectAction::new(
            Some(Creature::Player),
            card.free_to_play_once,
            card.energy_on_use,
            card.upgraded,
        );
        add_to_bottom(g, Action::Collect(a));
    }

    /// `upgrade()` (:38-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // :41-42 rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
