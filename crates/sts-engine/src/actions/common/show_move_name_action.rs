//! Java: com/megacrit/cardcrawl/actions/common/ShowMoveNameAction.java   [CALLS(single)]
//!
//! Its `msg` (the monster's `moveName`, which the constructor moves out of the monster) is
//! display text and not kept.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::MonRef;

#[derive(Clone, Debug, PartialEq)]
pub struct ShowMoveNameAction {
    pub base: ActionBase,
}

impl ShowMoveNameAction {
    /// `new ShowMoveNameAction(source)` (:22-27).
    pub fn new(source: MonRef) -> Self {
        let mut base = ActionBase::default();
        let m = Some(Creature::Monster(source));
        base.set_values2(m, m);
        base.action_type = Some(ActionType::Text);
        ShowMoveNameAction { base }
    }
}

impl ActionClass for ShowMoveNameAction {
    const CLASS: &'static str = "actions.common.ShowMoveNameAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:29-35): a `MoveNameEffect` (cosmetic), done.
    fn update(&mut self, _g: &mut Game) {
        self.base.is_done = true;
    }
}
