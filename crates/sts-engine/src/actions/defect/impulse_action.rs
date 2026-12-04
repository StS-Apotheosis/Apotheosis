//! Java: com/megacrit/cardcrawl/actions/defect/ImpulseAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::orbs;

/// `ImpulseAction` (a leaf action: `Action::Impulse`).
#[derive(Clone, Debug, PartialEq)]
pub struct ImpulseAction {
    pub base: ActionBase,
}

impl ImpulseAction {
    /// `new ImpulseAction()` (:10-12).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        ImpulseAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
        }
    }
}

impl LeafActionClass for ImpulseAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for ImpulseAction {
    const CLASS: &'static str = "actions.defect.ImpulseAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 137 instances.
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:15-29).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST && !g.player.orbs.is_empty() {
            // An enhanced-for over `player.orbs` (:18-21); neither hook changes the list.
            let mut i = 0;
            while i < g.player.orbs.len() {
                let cme_len = g.player.orbs.len();
                orbs::on_start_of_turn(g, i);
                orbs::on_end_of_turn(g, i);
                i += 1;
                crate::cme_guard!(cme_len, g.player.orbs.len(), i);
            }
            if abstract_player::has_relic(g, RelicId::Cables)
                && !g.player.orbs.as_slice()[0].is_empty_slot()
            {
                orbs::on_start_of_turn(g, 0);
                orbs::on_end_of_turn(g, 0);
            }
        }
        self.base.tick_duration();
    }
}
