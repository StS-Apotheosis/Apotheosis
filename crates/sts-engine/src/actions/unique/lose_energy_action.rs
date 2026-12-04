//! Java: com/megacrit/cardcrawl/actions/unique/LoseEnergyAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::ui::energy_panel;

#[derive(Clone, Debug, PartialEq)]
pub struct LoseEnergyAction {
    pub base: ActionBase,
    pub energy_loss: i32,
}

impl LoseEnergyAction {
    /// `new LoseEnergyAction(amount)` (:10-14).
    pub fn new(amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), Some(Creature::Player), 0);
        base.duration = ACTION_DUR_FAST;
        LoseEnergyAction {
            base,
            energy_loss: amount,
        }
    }
}

impl ActionClass for LoseEnergyAction {
    const CLASS: &'static str = "actions.unique.LoseEnergyAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("energyLoss", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:16-23).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            // player.loseEnergy(e) → EnergyPanel.useEnergy(e) (J:characters/AbstractPlayer.java:1791-1793)
            energy_panel::use_energy(g, self.energy_loss);
        }
        self.base.tick_duration();
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.energy_loss as i64)]
    }
}
