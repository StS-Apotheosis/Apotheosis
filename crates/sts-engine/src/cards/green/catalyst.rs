//! Java: com/megacrit/cardcrawl/cards/green/Catalyst.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::double_poison_action::DoublePoisonAction;
use crate::actions::unique::triple_poison_action::TriplePoisonAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Catalyst`.
pub struct Catalyst;

/// The generated id the class registers under (`CardId::Catalyst`).
pub const ID: CardId = CardId::Catalyst;

// `new Catalyst()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Catalyst {
    /// Everything it creates (DoublePoisonAction, TriplePoisonAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-37).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let upgraded = g.cards[c].upgraded;
        let target = m.map(Creature::Monster);
        let source = Some(Creature::Player);
        if !upgraded {
            // :33
            add_to_bottom(
                g,
                Action::DoublePoison(DoublePoisonAction::new(target, source)),
            );
        } else {
            // :35
            add_to_bottom(
                g,
                Action::TriplePoison(TriplePoisonAction::new(target, source)),
            );
        }
    }

    /// `upgrade()` (:40-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // :43-44, the description: text only.
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
