//! Java: com/megacrit/cardcrawl/actions/watcher/SkipEnemiesTurnAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;

/// `SkipEnemiesTurnAction` (a leaf action: `Action::SkipEnemiesTurn`).
#[derive(Clone, Debug, PartialEq)]
pub struct SkipEnemiesTurnAction {
    pub base: ActionBase,
}

impl SkipEnemiesTurnAction {
    /// The implicit constructor: the field initialisers only.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        SkipEnemiesTurnAction {
            base: ActionBase::default(),
        }
    }
}

impl LeafActionClass for SkipEnemiesTurnAction {
    /// Ported in full (wave unit W-t29-31).
    const PORTED: bool = true;
}

impl ActionClass for SkipEnemiesTurnAction {
    const CLASS: &'static str = "actions.watcher.SkipEnemiesTurnAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 31 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:8-11). The room's flag is read by the end-of-turn sequence
    /// (J:rooms/AbstractRoom.java:440: no `MonsterStartTurnAction`), by `getNextAction`
    /// (J:actions/GameActionManager.java:333: no `queueMonsters`; :368: no monster
    /// `applyEndOfTurnPowers`) and cleared at the next start-of-turn block (:389).
    fn update(&mut self, g: &mut Game) {
        g.room.skip_monster_turn = true; // :9
        self.base.is_done = true; // :10
    }
}
