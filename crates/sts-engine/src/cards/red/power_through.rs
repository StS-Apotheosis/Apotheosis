//! Java: com/megacrit/cardcrawl/cards/red/PowerThrough.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `PowerThrough`.
pub struct PowerThrough;

/// The generated id the class registers under (`CardId::PowerThrough`).
pub const ID: CardId = CardId::PowerThrough;

// `new PowerThrough()` (:16-30): the constructor's values come from the jar dump (`CardDef`);
// `cardsToPreview = new Wound()` (:29) is display.

impl CardClass for PowerThrough {
    /// Everything it creates (MakeTempCardInHandAction and its effects, Wound, GainBlockAction)
    /// is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36): two Wounds into the hand, then the block.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let wound = abstract_card::make_copy(CardId::Wound, &mut g.ids);
        let wound = g.cards.push(wound);
        let a = MakeTempCardInHandAction::new(g, wound, 2);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 5);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
