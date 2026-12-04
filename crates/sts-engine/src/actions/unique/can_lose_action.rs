//! Java: com/megacrit/cardcrawl/actions/unique/CanLoseAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;

/// `CanLoseAction`: no constructor, so every base field keeps its initialiser.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CanLoseAction {
    pub base: ActionBase,
}

impl CanLoseAction {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ActionClass for CanLoseAction {
    const CLASS: &'static str = "actions.unique.CanLoseAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:7-11): the room's `cannotLose` goes false.
    fn update(&mut self, g: &mut Game) {
        g.room.cannot_lose = false;
        self.base.is_done = true;
    }
}
