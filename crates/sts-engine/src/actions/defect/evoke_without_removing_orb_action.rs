//! Java: com/megacrit/cardcrawl/actions/defect/EvokeWithoutRemovingOrbAction.java   [CALLS(first)]
//!
//! Evokes the first orb `orbCount` times and leaves it in its slot
//! (`player.evokeWithoutLosingOrb()`). Core with the other evoke action (step-zero.md Q5).

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

#[derive(Clone, Debug, PartialEq)]
pub struct EvokeWithoutRemovingOrbAction {
    pub base: ActionBase,
    /// `int orbCount` (:8).
    pub orb_count: i32,
}

impl EvokeWithoutRemovingOrbAction {
    /// `new EvokeWithoutRemovingOrbAction(amount)` (:10-20): `startDuration` is
    /// `ACTION_DUR_FAST` under FAST_MODE and `ACTION_DUR_XFAST` without it (:11-15, the two
    /// the other way round from what their names say); the engine runs the pinned FAST_MODE composition (DESIGN §0 item 3).
    /// `actionType = DAMAGE`: the action survives the post-combat clear.
    pub fn new(amount: i32) -> Self {
        let mut base = ActionBase {
            start_duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        };
        base.duration = base.start_duration;
        base.action_type = Some(ActionType::Damage);
        EvokeWithoutRemovingOrbAction {
            base,
            orb_count: amount,
        }
    }
}

impl ActionClass for EvokeWithoutRemovingOrbAction {
    const CLASS: &'static str = "actions.defect.EvokeWithoutRemovingOrbAction";
    /// The jar's census (tools/scaffold/calls.json): `first`, measured on 134 instances (the
    /// evokes on call 1, then the 0.25F duration's tail).
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("orbCount", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:23-31).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == self.base.start_duration {
            for _ in 0..self.orb_count {
                abstract_player::evoke_without_losing_orb(g);
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.orb_count as i64)]
    }
}
