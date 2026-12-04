//! Java: com/megacrit/cardcrawl/actions/common/GainEnergyAction.java   [CALLS(first)]

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

#[derive(Clone, Debug, PartialEq)]
pub struct GainEnergyAction {
    pub base: ActionBase,
    pub energy_gain: i32,
}

impl GainEnergyAction {
    /// `new GainEnergyAction(amount)` (:11-15): `setValues(p, p, 0)`, then the duration. The
    /// constructor never sets `actionType` (it stays null).
    pub fn new(amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), Some(Creature::Player), 0);
        base.duration = ACTION_DUR_FAST;
        GainEnergyAction {
            base,
            energy_gain: amount,
        }
    }
}

impl ActionClass for GainEnergyAction {
    const CLASS: &'static str = "actions.common.GainEnergyAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("energyGain", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-29).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            abstract_player::gain_energy(g, self.energy_gain);
            game_action_manager::update_energy_gain(g, self.energy_gain);
            // An enhanced-for over `player.hand.group` (:23-25).
            let mut i = 0;
            while i < g.player.hand.len() {
                let cme_len = g.player.hand.len();
                let c = g.player.hand[i];
                abstract_card::trigger_on_gain_energy(g, c, self.energy_gain, true);
                i += 1;
                crate::cme_guard!(cme_len, g.player.hand.len(), i);
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.energy_gain as i64)]
    }
}
