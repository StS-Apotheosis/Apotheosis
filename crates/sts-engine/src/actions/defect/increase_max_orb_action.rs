//! Java: com/megacrit/cardcrawl/actions/defect/IncreaseMaxOrbAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

/// `IncreaseMaxOrbAction` (a leaf action: `Action::IncreaseMaxOrb`).
#[derive(Clone, Debug, PartialEq)]
pub struct IncreaseMaxOrbAction {
    pub base: ActionBase,
}

impl IncreaseMaxOrbAction {
    /// `new IncreaseMaxOrbAction(slotIncrease)` (:8-12).
    pub fn new(slot_increase: i32) -> Self {
        IncreaseMaxOrbAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                amount: slot_increase,
                action_type: Some(ActionType::Block),
                ..ActionBase::default()
            },
        }
    }
}

impl LeafActionClass for IncreaseMaxOrbAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for IncreaseMaxOrbAction {
    const CLASS: &'static str = "actions.defect.IncreaseMaxOrbAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 440 instances.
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
                abstract_player::increase_max_orb_slots(g, 1, true);
            }
        }
        self.base.tick_duration();
    }
}
