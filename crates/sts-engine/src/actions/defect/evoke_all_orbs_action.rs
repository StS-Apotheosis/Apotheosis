//! Java: com/megacrit/cardcrawl/actions/defect/EvokeAllOrbsAction.java   [CALLS(single)]

use crate::actions::defect::evoke_orb_action::EvokeOrbAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::game::Game;

/// `EvokeAllOrbsAction` (a leaf action: `Action::EvokeAllOrbs`).
#[derive(Clone, Debug, PartialEq)]
pub struct EvokeAllOrbsAction {
    pub base: ActionBase,
}

impl EvokeAllOrbsAction {
    /// `new EvokeAllOrbsAction()` (:7-9).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        EvokeAllOrbsAction {
            base: ActionBase {
                action_type: Some(ActionType::Damage),
                ..ActionBase::default()
            },
        }
    }
}

impl LeafActionClass for EvokeAllOrbsAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for EvokeAllOrbsAction {
    const CLASS: &'static str = "actions.defect.EvokeAllOrbsAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 34 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:12-18).
    fn update(&mut self, g: &mut Game) {
        // One EvokeOrbAction per slot, empty or not (`orbs.size()`).
        for _ in 0..g.player.orbs.len() {
            add_to_top(g, Action::EvokeOrb(EvokeOrbAction::new(1)));
        }
        self.base.is_done = true;
    }
}
