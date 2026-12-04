//! Java: com/megacrit/cardcrawl/actions/utility/HideHealthBarAction.java   [CALLS(single)]
//!
//! `hideHealthBar()` only fades the health bar (render state), but the class is not one of the
//! 15 cosmetic placeholders, so it keeps its full action record (`actionType` WAIT, `source`).

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::creature::Creature;
use crate::game::Game;

#[derive(Clone, Debug, PartialEq)]
pub struct HideHealthBarAction {
    pub base: ActionBase,
}

impl HideHealthBarAction {
    /// `new HideHealthBarAction(owner)` (:7-10): `actionType` WAIT and `source = owner`; target,
    /// amount and duration keep their initialisers.
    pub fn new(owner: Creature) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Wait),
            source: Some(owner),
            ..ActionBase::default()
        };
        HideHealthBarAction { base }
    }
}

impl ActionClass for HideHealthBarAction {
    const CLASS: &'static str = "actions.utility.HideHealthBarAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:12-16): `source.hideHealthBar()` (cosmetic), then done.
    fn update(&mut self, _g: &mut Game) {
        self.base.is_done = true;
    }
}
