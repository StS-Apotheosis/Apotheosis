//! Java: com/megacrit/cardcrawl/actions/watcher/JudgementAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::instant_kill_action::InstantKillAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

/// `JudgementAction` (a leaf action: `Action::Judgement`).
#[derive(Clone, Debug, PartialEq)]
pub struct JudgementAction {
    pub base: ActionBase,
    /// `int cutoff` (:10).
    pub cutoff: i32,
}

impl JudgementAction {
    /// `new JudgementAction(target, cutoff)` (:12-17).
    pub fn new(target: Option<Creature>, cutoff: i32) -> Self {
        JudgementAction {
            base: ActionBase {
                // :13-15 (`this.source = null` is the base's default)
                duration: ACTION_DUR_FAST,
                source: None,
                target,
                ..ActionBase::default()
            },
            cutoff,
        }
    }
}

impl LeafActionClass for JudgementAction {
    /// Everything it creates (InstantKillAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for JudgementAction {
    const CLASS: &'static str = "actions.watcher.JudgementAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 42 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("cutoff", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:20-26).
    fn update(&mut self, g: &mut Game) {
        // :21 `this.target.currentHealth` dereferences the target (a null one is an NPE)
        let t = self
            .base
            .target
            .expect("JudgementAction dereferences its target");
        if self.base.duration == ACTION_DUR_FAST
            && g.core(t).hp <= self.cutoff
            && matches!(t, Creature::Monster(_))
        {
            add_to_top(g, Action::InstantKill(InstantKillAction::new(t)));
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.cutoff as i64)]
    }
}
