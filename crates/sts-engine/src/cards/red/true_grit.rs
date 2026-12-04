//! Java: com/megacrit/cardcrawl/cards/red/TrueGrit.java

use crate::actions::Action;
use crate::actions::common::exhaust_action::ExhaustAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `TrueGrit`.
pub struct TrueGrit;

/// The generated id the class registers under (`CardId::TrueGrit`).
pub const ID: CardId = CardId::TrueGrit;

// `new TrueGrit()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for TrueGrit {
    /// Ported in full (M2, T3).
    const PORTED: bool = true;

    /// `use(p, m)` (:31-38).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let (block, upgraded) = (g.cards[c].block, g.cards[c].upgraded);
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        let a = if upgraded {
            // new ExhaustAction(1, false): (amount, canPickZero)
            ExhaustAction::new(1, false, false, false)
        } else {
            ExhaustAction::new(1, true, false, false)
        };
        add_to_bottom(g, Action::Exhaust(a));
    }

    /// `upgrade()` (:41-48): the description is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:51-53): the constructor (`new`)
}
