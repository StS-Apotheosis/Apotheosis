//! Java: com/megacrit/cardcrawl/actions/unique/TempestAction.java   [CALLS(single)]

use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player::{self, has_relic};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{OrbId, RelicId};
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::orbs;

/// `TempestAction` (a leaf action: `Action::Tempest`).
#[derive(Clone, Debug, PartialEq)]
pub struct TempestAction {
    pub base: ActionBase,
    /// `boolean freeToPlayOnce` (:12).
    pub free_to_play_once: bool,
    /// `AbstractPlayer p` (:13).
    pub p: Option<Creature>,
    /// `int energyOnUse` (:14).
    pub energy_on_use: i32,
    /// `boolean upgraded` (:15).
    pub upgraded: bool,
}

impl TempestAction {
    /// `new TempestAction(p, energyOnUse, upgraded, freeToPlayOnce)` (:17-24).
    pub fn new(
        p: Option<Creature>,
        energy_on_use: i32,
        upgraded: bool,
        free_to_play_once: bool,
    ) -> Self {
        TempestAction {
            base: ActionBase {
                duration: ACTION_DUR_XFAST,
                action_type: Some(ActionType::Special),
                ..ActionBase::default()
            },
            free_to_play_once,
            p,
            energy_on_use,
            upgraded,
        }
    }
}

impl LeafActionClass for TempestAction {
    /// Ported in full (the multi-character port's wave unit D-m20-25).
    const PORTED: bool = true;
}

impl ActionClass for TempestAction {
    const CLASS: &'static str = "actions.unique.TempestAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 36 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("freeToPlayOnce", FieldType::Bool),
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("energyOnUse", FieldType::Int),
        FieldDecl::new("upgraded", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:27-54).
    fn update(&mut self, g: &mut Game) {
        // `EnergyPanel.totalCount`
        let mut effect = g.player.energy;
        if self.energy_on_use != -1 {
            effect = self.energy_on_use;
        }
        if has_relic(g, RelicId::ChemicalX) {
            // A Java int `+=`: wraps at i32::MAX. getRelic("Chemical X").flash(): cosmetic.
            effect = effect.wrapping_add(2);
        }
        if self.upgraded {
            effect = effect.wrapping_add(1);
        }
        if effect > 0 {
            for _ in 0..effect {
                // `new Lightning()` is built here, with the Focus of now; the action holds it.
                let orb = orbs::new(g, OrbId::Lightning);
                add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
            }
            if !self.free_to_play_once {
                // `p.energy.use(EnergyPanel.totalCount)`
                let e = g.player.energy;
                abstract_player::energy_use(g, e);
            }
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.free_to_play_once),
            cx.creature(self.p),
            Value::Int(self.energy_on_use as i64),
            Value::Bool(self.upgraded),
        ]
    }
}
