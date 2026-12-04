//! Java: com/megacrit/cardcrawl/actions/unique/CannotLoseAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;

/// `CannotLoseAction`: no constructor, so every base field keeps its initialiser.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CannotLoseAction {
    pub base: ActionBase,
}

impl CannotLoseAction {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ActionClass for CannotLoseAction {
    const CLASS: &'static str = "actions.unique.CannotLoseAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:7-11): the room's `cannotLose` goes true (R-DEATH/R-ESCAPE then skip
    /// `endBattle`, J:monsters/AbstractMonster.java:1033, 1070).
    fn update(&mut self, g: &mut Game) {
        g.room.cannot_lose = true;
        self.base.is_done = true;
    }
}
