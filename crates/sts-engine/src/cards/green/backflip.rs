//! Java: com/megacrit/cardcrawl/cards/green/Backflip.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Backflip`.
pub struct Backflip;

/// The generated id the class registers under (`CardId::Backflip`).
pub const ID: CardId = CardId::Backflip;

// `new Backflip()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Backflip {
    /// Everything it creates (GainBlockAction, DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        let d = DrawCardAction::new(g, Some(Creature::Player), 2, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
