//! Java: com/megacrit/cardcrawl/actions/watcher/HaltAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::StanceId;

/// `HaltAction` (a leaf action: `Action::Halt`).
#[derive(Clone, Debug, PartialEq)]
pub struct HaltAction {
    pub base: ActionBase,
    /// `int additionalAmt` (:9).
    pub additional_amt: i32,
}

impl HaltAction {
    /// `new HaltAction(target, block, additional)` (:11-15).
    pub fn new(target: Option<Creature>, block: i32, additional: i32) -> Self {
        let base = ActionBase {
            target,
            amount: block,
            ..ActionBase::default()
        };
        HaltAction {
            base,
            additional_amt: additional,
        }
    }
}

impl LeafActionClass for HaltAction {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for HaltAction {
    const CLASS: &'static str = "actions.watcher.HaltAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 90 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("additionalAmt", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:18-26).
    /// The block plus the extra in Wrath, else the block, at the top.
    fn update(&mut self, g: &mut Game) {
        let target = self.base.target;
        let amount = if g.player.stance.id() == StanceId::Wrath {
            // :20
            self.base.amount.wrapping_add(self.additional_amt)
        } else {
            // :22
            self.base.amount
        };
        add_to_top(
            g,
            Action::GainBlock(GainBlockAction::with_target(target, amount)),
        );
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.additional_amt as i64)]
    }
}
