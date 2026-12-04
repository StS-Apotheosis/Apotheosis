//! Java: com/megacrit/cardcrawl/actions/common/ChangeStateAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::{self, MonRef};

#[derive(Clone, Debug, PartialEq)]
pub struct ChangeStateAction {
    pub base: ActionBase,
    pub called: bool,
    pub m: MonRef,
    /// The Java string literal the caller passes (M1 plan Decision 5).
    pub state_name: &'static str,
}

impl ChangeStateAction {
    /// `new ChangeStateAction(monster, stateName)` (:11-15). Only `actionType` is set: `setValues`
    /// is never called, so `duration`, `amount`, `target` and `source` keep their field
    /// initialisers (0, 0, null, null; M1 plan Decision 6).
    pub fn new(monster: MonRef, state_name: &'static str) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Special),
            ..ActionBase::default()
        };
        ChangeStateAction {
            base,
            called: false,
            m: monster,
            state_name,
        }
    }
}

impl ActionClass for ChangeStateAction {
    const CLASS: &'static str = "actions.common.ChangeStateAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("called", FieldType::Bool),
        FieldDecl::new("m", FieldType::Creature),
        FieldDecl::new("stateName", FieldType::String),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-24): no `tickDuration`, done on the first call.
    fn update(&mut self, g: &mut Game) {
        if !self.called {
            monsters::change_state(g, self.m, self.state_name);
            self.called = true;
            self.base.is_done = true;
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.called),
            cx.creature(Some(Creature::Monster(self.m))),
            Value::str(self.state_name),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/ChangeStateAction.java): the base fields the constructor
    //! leaves at their initialisers, and one call to `update()` finishing the action.

    use super::*;
    use crate::actions::{Action, ActionClass};

    #[test]
    fn only_the_action_type_is_set() {
        let a = ChangeStateAction::new(MonRef(0), "OPEN");
        assert_eq!(
            a.base,
            ActionBase {
                action_type: Some(ActionType::Special),
                ..ActionBase::default()
            }
        );
        assert_eq!(a.base.duration.to_bits(), 0);
        assert_eq!(
            (a.base.amount, a.base.target, a.base.source),
            (0, None, None)
        );
        assert!(!a.called);
        assert_eq!(a.state_name, "OPEN");
        assert_eq!(
            Action::ChangeState(a).class(),
            <ChangeStateAction as ActionClass>::CLASS
        );
    }

    /// One `update()` calls `changeState` and finishes (CALLS single). A Cultist has the base,
    /// empty `changeState` (J:monsters/AbstractMonster.java:1221-1222).
    #[test]
    fn one_call_finishes() {
        let mut g = crate::spec::start_combat(
            &crate::spec::CombatSpec::ironclad_starter(
                3,
                crate::generated::ids::EncounterId::Cultist,
            ),
            crate::trace::TraceOpts::NONE,
        )
        .unwrap();
        let m = g.mons.list[0].r;
        let before = g.mons.list[0].clone();
        let mut a = ChangeStateAction::new(m, "ATTACK");
        a.update(&mut g);
        assert!(a.called && a.base.is_done);
        assert_eq!(g.mons.list[0], before);
    }
}
