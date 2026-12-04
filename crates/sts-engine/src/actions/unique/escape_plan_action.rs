//! Java: com/megacrit/cardcrawl/actions/unique/EscapePlanAction.java   [CALLS(single)]

use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;

/// `EscapePlanAction` (a leaf action: `Action::EscapePlan`).
#[derive(Clone, Debug, PartialEq)]
pub struct EscapePlanAction {
    pub base: ActionBase,
    /// `int blockGain` (:10).
    pub block_gain: i32,
}

impl EscapePlanAction {
    /// `new EscapePlanAction(blockGain)` (:12-16).
    pub fn new(block_gain: i32) -> Self {
        let base = ActionBase {
            duration: 0.0,
            action_type: Some(ActionType::Wait),
            ..ActionBase::default()
        };
        EscapePlanAction { base, block_gain }
    }
}

impl LeafActionClass for EscapePlanAction {
    /// Everything it creates (GainBlockAction) is ported; it reads the draw history.
    const PORTED: bool = true;
}

impl ActionClass for EscapePlanAction {
    const CLASS: &'static str = "actions.unique.EscapePlanAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 49 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("blockGain", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-28).
    fn update(&mut self, g: &mut Game) {
        // `DrawCardAction.drawnCards` is `g.am.drawn_cards`.
        let skill =
            g.am.drawn_cards
                .iter()
                .any(|&c| g.cards[c].card_type() == CardType::Skill);
        if skill {
            let p = Some(Creature::Player);
            let a = GainBlockAction::new(p, p, self.block_gain);
            add_to_top(g, Action::GainBlock(a));
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.block_gain as i64)]
    }
}
