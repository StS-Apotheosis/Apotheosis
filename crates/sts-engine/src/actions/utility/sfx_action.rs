//! Java: com/megacrit/cardcrawl/actions/utility/SFXAction.java   [CALLS(single)]
//!
//! Plays a sound; no logic. Not one of the 15 cosmetic classes (so it keeps its full action
//! record), but FAST_MODE decides its presence in some call sites (DESIGN §9.6 item 6). The
//! sound key and pitch are not kept.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;

#[derive(Clone, Debug, PartialEq)]
pub struct SfxAction {
    pub base: ActionBase,
}

impl SfxAction {
    /// `new SFXAction(key, pitchVar, pitchAdjust)` (:16-21).
    pub fn new() -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Wait),
            ..ActionBase::default()
        };
        SfxAction { base }
    }
}

impl Default for SfxAction {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for SfxAction {
    const CLASS: &'static str = "actions.utility.SFXAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];
    const FAST_DEPENDENT: bool = true;

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:23-31).
    fn update(&mut self, _g: &mut Game) {
        self.base.is_done = true;
    }
}
