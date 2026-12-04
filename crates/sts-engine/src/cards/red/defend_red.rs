//! Java: com/megacrit/cardcrawl/cards/red/Defend_Red.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `DefendRed`.
pub struct DefendRed;

/// The generated id the class registers under (`CardId::DefendR`).
pub const ID: CardId = CardId::DefendR;

impl CardClass for DefendRed {
    /// Ported in full (M0).
    const PORTED: bool = true;

    /// `use(p, m)` (:30-37), the non-debug branch.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
    }

    /// `upgrade()` (:39-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }
}
