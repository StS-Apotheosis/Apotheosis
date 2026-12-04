//! Java: com/megacrit/cardcrawl/actions/defect/AggregateEnergyAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

/// `AggregateEnergyAction` (a leaf action: `Action::AggregateEnergy`).
#[derive(Clone, Debug, PartialEq)]
pub struct AggregateEnergyAction {
    pub base: ActionBase,
    /// `int divideAmount` (:8).
    pub divide_amount: i32,
}

impl AggregateEnergyAction {
    /// `new AggregateEnergyAction(divideAmountNum)` (:10-13).
    pub fn new(divide_amount_num: i32) -> Self {
        // :11-12; no `setValues`, no `actionType`.
        AggregateEnergyAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            divide_amount: divide_amount_num,
        }
    }
}

impl LeafActionClass for AggregateEnergyAction {
    /// It creates nothing.
    const PORTED: bool = true;
}

impl ActionClass for AggregateEnergyAction {
    const CLASS: &'static str = "actions.defect.AggregateEnergyAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 51 instances.
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("divideAmount", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:16-22).
    fn update(&mut self, g: &mut Game) {
        // :17-19: the draw pile's size (public) over `divideAmount`, Java's int division.
        if self.base.duration == ACTION_DUR_FAST {
            let e = g.player.draw.len() as i32 / self.divide_amount;
            abstract_player::gain_energy(g, e);
        }
        // :21
        self.base.tick_duration();
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::int(self.divide_amount)]
    }
}
