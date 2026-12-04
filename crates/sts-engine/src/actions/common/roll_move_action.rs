//! Java: com/megacrit/cardcrawl/actions/common/RollMoveAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::{MonRef, abstract_monster};

#[derive(Clone, Debug, PartialEq)]
pub struct RollMoveAction {
    pub base: ActionBase,
    pub monster: MonRef,
}

impl RollMoveAction {
    /// `new RollMoveAction(monster)` (:10-12).
    pub fn new(monster: MonRef) -> Self {
        RollMoveAction {
            base: ActionBase::default(),
            monster,
        }
    }
}

impl ActionClass for RollMoveAction {
    const CLASS: &'static str = "actions.common.RollMoveAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("monster", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:14-18).
    fn update(&mut self, g: &mut Game) {
        abstract_monster::roll_move(g, self.monster);
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(Creature::Monster(self.monster)))]
    }
}
