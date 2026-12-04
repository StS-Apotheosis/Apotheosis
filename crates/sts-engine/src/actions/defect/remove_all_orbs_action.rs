//! Java: com/megacrit/cardcrawl/actions/defect/RemoveAllOrbsAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::game::Game;

/// `RemoveAllOrbsAction` (a leaf action: `Action::RemoveAllOrbs`).
#[derive(Clone, Debug, PartialEq)]
pub struct RemoveAllOrbsAction {
    pub base: ActionBase,
}

impl RemoveAllOrbsAction {
    /// `new RemoveAllOrbsAction()` (:7-9).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        RemoveAllOrbsAction {
            base: ActionBase {
                action_type: Some(ActionType::Special),
                ..ActionBase::default()
            },
        }
    }
}

impl LeafActionClass for RemoveAllOrbsAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for RemoveAllOrbsAction {
    const CLASS: &'static str = "actions.defect.RemoveAllOrbsAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 70 instances.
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
        // `removeNextOrb()` does nothing with an empty first slot, so a row with an orb behind
        // an empty slot would loop for ever, in Java too; every removal moves the row forward,
        // so the orbs are always at the front.
        while abstract_player::filled_orb_count(g) > 0 {
            abstract_player::remove_next_orb(g);
        }
        self.base.is_done = true;
    }
}
