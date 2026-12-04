//! Java: com/megacrit/cardcrawl/actions/defect/DarkImpulseAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::{OrbId, RelicId};
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::orbs;

/// `DarkImpulseAction` (a leaf action: `Action::DarkImpulse`).
#[derive(Clone, Debug, PartialEq)]
pub struct DarkImpulseAction {
    pub base: ActionBase,
}

impl DarkImpulseAction {
    /// `new DarkImpulseAction()` (:11-13).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        DarkImpulseAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
        }
    }
}

impl LeafActionClass for DarkImpulseAction {
    /// Ported in full (the multi-character port's wave unit D-m20-25).
    const PORTED: bool = true;
}

impl ActionClass for DarkImpulseAction {
    const CLASS: &'static str = "actions.defect.DarkImpulseAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 21 instances.
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:16-34).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST && !g.player.orbs.is_empty() {
            // An enhanced-for over `player.orbs` (:18-23); neither hook changes the list.
            let mut i = 0;
            while i < g.player.orbs.len() {
                let cme_len = g.player.orbs.len();
                if g.player.orbs.as_slice()[i].id == OrbId::Dark {
                    orbs::on_start_of_turn(g, i);
                    orbs::on_end_of_turn(g, i);
                }
                i += 1;
                crate::cme_guard!(cme_len, g.player.orbs.len(), i);
            }
            // `!(orbs.get(0) instanceof EmptyOrbSlot) && orbs.get(0) instanceof Dark`: the
            // second test implies the first.
            if abstract_player::has_relic(g, RelicId::Cables)
                && g.player.orbs.as_slice()[0].id == OrbId::Dark
            {
                orbs::on_start_of_turn(g, 0);
                orbs::on_end_of_turn(g, 0);
            }
        }
        self.base.tick_duration();
    }
}
