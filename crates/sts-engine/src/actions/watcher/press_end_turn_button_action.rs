//! Java: com/megacrit/cardcrawl/actions/watcher/PressEndTurnButtonAction.java   [CALLS(single)]

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;

/// `PressEndTurnButtonAction` (a leaf action: `Action::PressEndTurnButton`).
#[derive(Clone, Debug, PartialEq)]
pub struct PressEndTurnButtonAction {
    pub base: ActionBase,
}

impl PressEndTurnButtonAction {
    /// The implicit constructor: the field initialisers only.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        PressEndTurnButtonAction {
            base: ActionBase::default(),
        }
    }
}

impl LeafActionClass for PressEndTurnButtonAction {
    /// Ported in full (wave unit W-t29-31).
    const PORTED: bool = true;
}

impl ActionClass for PressEndTurnButtonAction {
    const CLASS: &'static str = "actions.watcher.PressEndTurnButtonAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 131 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:8-11): `callEndTurnEarlySequence()`
    /// (J:actions/GameActionManager.java:423-440) from the player's own action queue; the
    /// actions still queued behind this one (the card's `UseCardAction`) run before the
    /// end-of-turn sequence the queued end turn starts.
    fn update(&mut self, g: &mut Game) {
        game_action_manager::call_end_turn_early_sequence(g); // :9
        self.base.is_done = true; // :10
    }
}
