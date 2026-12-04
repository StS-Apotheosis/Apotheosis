//! Java: com/megacrit/cardcrawl/actions/common/RemoveAllBlockAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::creature::{self, Creature};
use crate::game::Game;

/// `DUR` = 0.25F (:7).
const DUR: f32 = 0.25;

/// `RemoveAllBlockAction` (a leaf action: `Action::RemoveAllBlock`).
#[derive(Clone, Debug, PartialEq)]
pub struct RemoveAllBlockAction {
    pub base: ActionBase,
}

impl RemoveAllBlockAction {
    /// `new RemoveAllBlockAction(target, source)` (:9-13).
    pub fn new(target: Option<Creature>, source: Option<Creature>) -> Self {
        let mut base = ActionBase::default();
        // :10, `setValues(target, source, this.amount)`: the amount is the field's 0.
        let amount = base.amount;
        base.set_values(target, source, amount);
        base.action_type = Some(ActionType::Block);
        // :12, `duration = 0.25F` (`startDuration` stays 0).
        base.duration = DUR;
        RemoveAllBlockAction { base }
    }
}

impl LeafActionClass for RemoveAllBlockAction {
    /// Ported in full.
    const PORTED: bool = true;
}

impl ActionClass for RemoveAllBlockAction {
    const CLASS: &'static str = "actions.common.RemoveAllBlockAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 55 instances.
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:16-22).
    fn update(&mut self, g: &mut Game) {
        let t = self
            .base
            .target
            .expect("RemoveAllBlockAction dereferences its target");
        // :17, the first call only (`duration == 0.25F`), a living target with block.
        if !g.core(t).is_dying
            && !g.core(t).is_dead
            && self.base.duration == DUR
            && g.core(t).block > 0
        {
            // :18, `loseBlock()`: all of it.
            creature::lose_block_all(g, t);
        }
        // :21
        self.base.tick_duration();
    }
}
