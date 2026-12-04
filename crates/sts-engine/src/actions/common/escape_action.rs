//! Java: com/megacrit/cardcrawl/actions/common/EscapeAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::{MonRef, abstract_monster};

/// The constructor's and the first-call guard's literal 0.5F (:10, :15).
const DURATION: f32 = 0.5;

#[derive(Clone, Debug, PartialEq)]
pub struct EscapeAction {
    pub base: ActionBase,
}

impl EscapeAction {
    /// `new EscapeAction(source)` (:7-12): `setValues(source, source)` (target and source the
    /// monster, amount 0), then duration 0.5 and `actionType` TEXT.
    pub fn new(source: MonRef) -> Self {
        let me = Some(Creature::Monster(source));
        let mut base = ActionBase::default();
        base.set_values2(me, me);
        base.duration = DURATION;
        base.action_type = Some(ActionType::Text);
        EscapeAction { base }
    }
}

impl ActionClass for EscapeAction {
    const CLASS: &'static str = "actions.common.EscapeAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:13-21): on the first call `((AbstractMonster) source).escape()`, then
    /// `tickDuration()`. No `shouldCancelAction`: a dying source still escapes.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == DURATION {
            let Some(Creature::Monster(m)) = self.base.source else {
                unreachable!("EscapeAction's source is the monster its constructor took")
            };
            abstract_monster::escape(g, m);
        }
        self.base.tick_duration();
    }
}
