//! Java: com/megacrit/cardcrawl/actions/unique/GainEnergyIfDiscardAction.java   [CALLS(single)]

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

/// `GainEnergyIfDiscardAction` (a leaf action: `Action::GainEnergyIfDiscard`).
#[derive(Clone, Debug, PartialEq)]
pub struct GainEnergyIfDiscardAction {
    pub base: ActionBase,
    /// `int energyGain` (:10).
    pub energy_gain: i32,
}

impl GainEnergyIfDiscardAction {
    /// `new GainEnergyIfDiscardAction(amount)` (:12-16).
    pub fn new(amount: i32) -> Self {
        let mut base = ActionBase::default();
        // :13, `setValues(player, player, 0)`; the constructor never sets `actionType`.
        base.set_values(Some(Creature::Player), Some(Creature::Player), 0);
        base.duration = ACTION_DUR_FAST;
        GainEnergyIfDiscardAction {
            base,
            energy_gain: amount,
        }
    }
}

impl LeafActionClass for GainEnergyIfDiscardAction {
    /// Ported in full.
    const PORTED: bool = true;
}

impl ActionClass for GainEnergyIfDiscardAction {
    const CLASS: &'static str = "actions.unique.GainEnergyIfDiscardAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 42 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("energyGain", FieldType::Int)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-30).
    fn update(&mut self, g: &mut Game) {
        // :20, the static `GameActionManager.totalDiscardedThisTurn`.
        if g.am.total_discarded_this_turn > 0 {
            abstract_player::gain_energy(g, self.energy_gain);
            game_action_manager::update_energy_gain(g, self.energy_gain);
            // An enhanced-for over `player.hand.group` (:24-26).
            let mut i = 0;
            while i < g.player.hand.len() {
                let cme_len = g.player.hand.len();
                let c = g.player.hand[i];
                abstract_card::trigger_on_gain_energy(g, c, self.energy_gain, true);
                i += 1;
                crate::cme_guard!(cme_len, g.player.hand.len(), i);
            }
        }
        // :29: done on its one call (no duration tick).
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Int(self.energy_gain as i64)]
    }
}
