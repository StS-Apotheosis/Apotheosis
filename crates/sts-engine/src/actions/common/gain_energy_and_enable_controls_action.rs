//! Java: com/megacrit/cardcrawl/actions/common/GainEnergyAndEnableControlsAction.java
//! [CALLS(first)]

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::powers;
use crate::relics;

#[derive(Clone, Debug, PartialEq)]
pub struct GainEnergyAndEnableControlsAction {
    pub base: ActionBase,
    pub energy_gain: i32,
}

impl GainEnergyAndEnableControlsAction {
    /// `new GainEnergyAndEnableControlsAction(amount)` (:12-15).
    pub fn new(amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), Some(Creature::Player), 0);
        GainEnergyAndEnableControlsAction {
            base,
            energy_gain: amount,
        }
    }
}

impl ActionClass for GainEnergyAndEnableControlsAction {
    const CLASS: &'static str = "actions.common.GainEnergyAndEnableControlsAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("energyGain", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-39).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == 0.5 {
            abstract_player::gain_energy(g, self.energy_gain);
            game_action_manager::update_energy_gain(g, self.energy_gain);
            let mut i = 0;
            while i < g.player.hand.len() {
                let c = g.player.hand[i];
                abstract_card::trigger_on_gain_energy(g, c, self.energy_gain, false);
                i += 1;
            }
            let mut i = 0;
            while i < g.player.relics.len() {
                relics::on_energy_recharge(g, i);
                i += 1;
            }
            let mut i = 0;
            while i < g.player.c.powers.len() {
                let p = g.player.c.powers[i];
                powers::on_energy_recharge(g, p);
                i += 1;
            }
            g.am.turn_has_ended = false;
        }
        self.base.tick_duration();
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.energy_gain as i64)]
    }
}
