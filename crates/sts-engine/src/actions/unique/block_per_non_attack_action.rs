//! Java: com/megacrit/cardcrawl/actions/unique/BlockPerNonAttackAction.java   [CALLS(single)]

use crate::actions::common::exhaust_specific_card_action::ExhaustSpecificCardAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::Pile;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;

#[derive(Clone, Debug, PartialEq)]
pub struct BlockPerNonAttackAction {
    pub base: ActionBase,
    pub block_per_card: i32,
}

impl BlockPerNonAttackAction {
    /// `new BlockPerNonAttackAction(blockAmount)` (:13-17).
    pub fn new(block_amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values2(Some(Creature::Player), Some(Creature::Player));
        base.action_type = Some(ActionType::Block);
        BlockPerNonAttackAction {
            base,
            block_per_card: block_amount,
        }
    }
}

impl ActionClass for BlockPerNonAttackAction {
    const CLASS: &'static str = "actions.unique.BlockPerNonAttackAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("blockPerCard", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-38): all the `GainBlockAction`s go on top first, then the exhausts on top
    /// of them, so the cards are exhausted (right to left) before any block is gained.
    fn update(&mut self, g: &mut Game) {
        // `cardsToExhaust`, in the reusable scratch list (no allocation).
        let mut cards_to_exhaust = std::mem::take(&mut g.scratch.cards);
        cards_to_exhaust.clear();
        for &c in &g.player.hand {
            if g.cards[c].card_type() != CardType::Attack {
                cards_to_exhaust.push(c);
            }
        }
        for _ in &cards_to_exhaust {
            let a = GainBlockAction::new(
                Some(Creature::Player),
                Some(Creature::Player),
                self.block_per_card,
            );
            add_to_top(g, Action::GainBlock(a));
        }
        for &c in &cards_to_exhaust {
            let a = ExhaustSpecificCardAction::new(c, Pile::Hand);
            add_to_top(g, Action::ExhaustSpecificCard(a));
        }
        cards_to_exhaust.clear();
        g.scratch.cards = cards_to_exhaust;
        self.base.is_done = true;
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.block_per_card as i64)]
    }
}
