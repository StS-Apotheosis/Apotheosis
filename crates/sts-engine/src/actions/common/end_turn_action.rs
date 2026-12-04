//! Java: com/megacrit/cardcrawl/actions/common/EndTurnAction.java   [CALLS(single)]

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct EndTurnAction {
    pub base: ActionBase,
}

impl EndTurnAction {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ActionClass for EndTurnAction {
    const CLASS: &'static str = "actions.common.EndTurnAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:8-16); the `EnemyTurnEffect` is cosmetic.
    fn update(&mut self, g: &mut Game) {
        game_action_manager::end_turn(g);
        self.base.is_done = true;
    }
}
