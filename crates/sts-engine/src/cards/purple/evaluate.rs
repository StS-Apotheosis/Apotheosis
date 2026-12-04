//! Java: com/megacrit/cardcrawl/cards/purple/Evaluate.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Evaluate`.
pub struct Evaluate;

/// The generated id the class registers under (`CardId::Evaluate`).
pub const ID: CardId = CardId::Evaluate;

// `new Evaluate()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Evaluate {
    /// Everything it creates (GainBlockAction, MakeTempCardInDrawPileAction, Insight) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-37).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
        // `new Insight()` (:35)
        let insight = abstract_card::make_copy(CardId::Insight, &mut g.ids);
        let card = g.cards.push(insight);
        let a = MakeTempCardInDrawPileAction::new(card, 1, true, true, false);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
    }

    /// `upgrade()` (:45-50).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:40-42): the constructor (`new`)
}
