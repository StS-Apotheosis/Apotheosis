//! Java: com/megacrit/cardcrawl/actions/defect/EvokeOrbAction.java   [CALLS(single)]
//!
//! Evokes the first orb `orbCount` times (`player.evokeOrb()`, which takes the orb out of its
//! slot). A core action: `channelOrb` queues one when every slot is full
//! (J:characters/AbstractPlayer.java:2625).

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player;
use crate::game::Game;

#[derive(Clone, Debug, PartialEq)]
pub struct EvokeOrbAction {
    pub base: ActionBase,
    /// `int orbCount` (:8).
    pub orb_count: i32,
}

impl EvokeOrbAction {
    /// `new EvokeOrbAction(amount)` (:10-20). The constructor sets `duration` by FAST_MODE
    /// (:11-15) and then overwrites it with `startDuration` (:17), which nothing has set: both
    /// stay 0, so the first `tickDuration()` ends the action. `actionType = DAMAGE`: the action
    /// survives the post-combat clear (J:actions/GameActionManager.java:118-130).
    pub fn new(amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.duration = base.start_duration;
        base.action_type = Some(ActionType::Damage);
        EvokeOrbAction {
            base,
            orb_count: amount,
        }
    }
}

impl ActionClass for EvokeOrbAction {
    const CLASS: &'static str = "actions.defect.EvokeOrbAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 1,244 instances.
    const CALLS: Calls = Calls::Single;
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
                abstract_player::evoke_orb(g);
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.orb_count as i64)]
    }
}
