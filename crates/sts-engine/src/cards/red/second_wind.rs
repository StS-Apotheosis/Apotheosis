//! Java: com/megacrit/cardcrawl/cards/red/SecondWind.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::block_per_non_attack_action::BlockPerNonAttackAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SecondWind`.
pub struct SecondWind;

/// The generated id the class registers under (`CardId::SecondWind`).
pub const ID: CardId = CardId::SecondWind;

// `new SecondWind()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SecondWind {
    /// Ported in full (M2 T1b).
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        add_to_bottom(
            g,
            Action::BlockPerNonAttack(BlockPerNonAttackAction::new(block)),
        );
    }

    /// `upgrade()` (:35-40).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
