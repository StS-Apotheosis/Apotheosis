//! Java: com/megacrit/cardcrawl/actions/common/EnableEndTurnButtonAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;
use crate::ui::end_turn_button;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct EnableEndTurnButtonAction {
    pub base: ActionBase,
}

impl EnableEndTurnButtonAction {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ActionClass for EnableEndTurnButtonAction {
    const CLASS: &'static str = "actions.common.EnableEndTurnButtonAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:7-11).
    fn update(&mut self, g: &mut Game) {
        end_turn_button::enable(g);
        self.base.is_done = true;
    }
}
