//! Java: com/megacrit/cardcrawl/actions/defect/DoubleEnergyAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

/// `DoubleEnergyAction` (a leaf action: `Action::DoubleEnergy`).
#[derive(Clone, Debug, PartialEq)]
pub struct DoubleEnergyAction {
    pub base: ActionBase,
}

impl DoubleEnergyAction {
    /// `new DoubleEnergyAction()` (:9-11). Only the duration is set: `setValues` is never
    /// called and `actionType` stays null.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        DoubleEnergyAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
        }
    }
}

impl LeafActionClass for DoubleEnergyAction {
    /// Ported in full: it gains energy only (no action, power or card made).
    const PORTED: bool = true;
}

impl ActionClass for DoubleEnergyAction {
    const CLASS: &'static str = "actions.defect.DoubleEnergyAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 47 instances.
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:14-20).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            // `player.gainEnergy(EnergyPanel.totalCount)`: the panel's count (`g.player.energy`)
            // is read before the call adds it.
            let total = g.player.energy;
            abstract_player::gain_energy(g, total);
        }
        self.base.tick_duration();
    }
}
