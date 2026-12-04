//! Java: com/megacrit/cardcrawl/cards/purple/DeceiveReality.java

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

/// `DeceiveReality`.
pub struct DeceiveReality;

/// The generated id the class registers under (`CardId::DeceiveReality`).
pub const ID: CardId = CardId::DeceiveReality;

// `new DeceiveReality()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DeceiveReality {
    /// Everything it creates (GainBlockAction, MakeTempCardInHandAction, Safety) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        // `cardsToPreview.makeStatEquivalentCopy()` (:35): the preview is a fresh Safety, never
        // upgraded, so its copy is a fresh Safety.
        let safety = abstract_card::make_copy(CardId::Safety, &mut g.ids);
        let safety = g.cards.push(safety);
        let a = MakeTempCardInHandAction::new(g, safety, 1);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
