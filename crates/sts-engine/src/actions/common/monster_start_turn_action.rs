//! Java: com/megacrit/cardcrawl/actions/common/MonsterStartTurnAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::monsters::monster_group;

#[derive(Clone, Debug, PartialEq)]
pub struct MonsterStartTurnAction {
    pub base: ActionBase,
}

impl MonsterStartTurnAction {
    /// `new MonsterStartTurnAction()` (:10-12): `DURATION = Settings.ACTION_DUR_FAST`.
    pub fn new() -> Self {
        MonsterStartTurnAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
        }
    }
}

impl Default for MonsterStartTurnAction {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for MonsterStartTurnAction {
    const CLASS: &'static str = "actions.common.MonsterStartTurnAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:14-22).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            self.base.is_done = true;
            monster_group::apply_pre_turn_logic(g);
        }
        self.base.tick_duration();
    }
}
