//! Java: com/megacrit/cardcrawl/actions/defect/DecreaseMaxOrbAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

/// `DecreaseMaxOrbAction` (a leaf action: `Action::DecreaseMaxOrb`).
#[derive(Clone, Debug, PartialEq)]
pub struct DecreaseMaxOrbAction {
    pub base: ActionBase,
}

impl DecreaseMaxOrbAction {
    /// `new DecreaseMaxOrbAction(slotDecrease)` (:8-12).
    pub fn new(slot_decrease: i32) -> Self {
        DecreaseMaxOrbAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                amount: slot_decrease,
                action_type: Some(ActionType::Block),
                ..ActionBase::default()
            },
        }
    }
}

impl LeafActionClass for DecreaseMaxOrbAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for DecreaseMaxOrbAction {
    const CLASS: &'static str = "actions.defect.DecreaseMaxOrbAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 39 instances.
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:15-23).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            for _ in 0..self.base.amount {
                abstract_player::decrease_max_orb_slots(g, 1);
            }
        }
        self.base.tick_duration();
    }
}
