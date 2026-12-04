//! Java: com/megacrit/cardcrawl/actions/watcher/NotStanceCheckAction.java   [CALLS(single)]

use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{Action, ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::game::Game;

/// `NotStanceCheckAction` (a leaf action: `Action::NotStanceCheck`).
#[derive(Clone, Debug, PartialEq)]
pub struct NotStanceCheckAction {
    pub base: ActionBase,
    /// `AbstractGameAction actionToBuffer` (:7).
    pub action_to_buffer: Option<Box<Action>>,
    /// `String stanceToCheck` (:8).
    pub stance_to_check: &'static str,
}

impl NotStanceCheckAction {
    /// `new NotStanceCheckAction(stanceToCheck, actionToCheck)` (:10-13): the two fields
    /// alone; no `setValues`, no duration, no action type.
    pub fn new(stance_to_check: &'static str, action_to_check: Action) -> Self {
        NotStanceCheckAction {
            base: ActionBase::default(),
            action_to_buffer: Some(Box::new(action_to_check)),
            stance_to_check,
        }
    }
}

impl LeafActionClass for NotStanceCheckAction {
    /// It creates nothing of its own (it queues the action its caller built).
    const PORTED: bool = true;
}

impl ActionClass for NotStanceCheckAction {
    const CLASS: &'static str = "actions.watcher.NotStanceCheckAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 159 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("actionToBuffer", FieldType::Action),
        FieldDecl::new("stanceToCheck", FieldType::String),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:16-22): the buffered action to the bottom unless the player stands in
    /// `stanceToCheck`; done on the first call. The object stays in the field (Java queues the
    /// same reference; the queue here holds a copy made at this moment).
    fn update(&mut self, g: &mut Game) {
        if g.player.stance.id().java_id() != self.stance_to_check
            && let Some(a) = &self.action_to_buffer
        {
            add_to_bottom(g, (**a).clone());
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::opt(self.action_to_buffer.as_deref(), |a| cx.action(a)),
            Value::str(self.stance_to_check),
        ]
    }
}
