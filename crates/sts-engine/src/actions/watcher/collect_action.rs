//! Java: com/megacrit/cardcrawl/actions/watcher/CollectAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player::{self, has_relic};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::powers::collect_power;

/// `CollectAction` (a leaf action: `Action::Collect`).
#[derive(Clone, Debug, PartialEq)]
pub struct CollectAction {
    pub base: ActionBase,
    /// `boolean freeToPlayOnce` (:11).
    pub free_to_play_once: bool,
    /// `boolean upgraded` (:12).
    pub upgraded: bool,
    /// `AbstractPlayer p` (:13).
    pub p: Option<Creature>,
    /// `int energyOnUse` (:14).
    pub energy_on_use: i32,
}

impl CollectAction {
    /// `new CollectAction(p, freeToPlayOnce, energyOnUse, upgraded)` (:16-23).
    pub fn new(
        p: Option<Creature>,
        free_to_play_once: bool,
        energy_on_use: i32,
        upgraded: bool,
    ) -> Self {
        // :19-20 XFAST, SPECIAL; no `setValues` (the base target and source stay null).
        let base = ActionBase {
            duration: ACTION_DUR_XFAST,
            action_type: Some(ActionType::Special),
            ..ActionBase::default()
        };
        CollectAction {
            base,
            free_to_play_once,
            upgraded,
            p,
            energy_on_use,
        }
    }
}

impl LeafActionClass for CollectAction {
    /// Everything it creates (ApplyPowerAction, CollectPower) is ported: the X-cost pattern of
    /// `MalaiseAction`.
    const PORTED: bool = true;
}

impl ActionClass for CollectAction {
    const CLASS: &'static str = "actions.watcher.CollectAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 28 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("freeToPlayOnce", FieldType::Bool),
        FieldDecl::new("upgraded", FieldType::Bool),
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("energyOnUse", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:26-49).
    fn update(&mut self, g: &mut Game) {
        // :27-30, `EnergyPanel.totalCount` unless the card recorded `energyOnUse`.
        let mut effect = g.player.energy;
        if self.energy_on_use != -1 {
            effect = self.energy_on_use;
        }
        // :32-35, `p.hasRelic("Chemical X")`; `flash()`: cosmetic.
        if has_relic(g, RelicId::ChemicalX) {
            effect = effect.wrapping_add(2);
        }
        // :37-39
        if self.upgraded {
            effect = effect.wrapping_add(1);
        }
        // :41-46
        if effect > 0 {
            let p = self.p.expect("CollectAction's player");
            let power = collect_power::new(p, effect);
            let a = ApplyPowerAction::new(g, self.p, self.p, power, effect);
            add_to_bottom(g, Action::ApplyPower(a));
            if !self.free_to_play_once {
                // :44, `p.energy.use(EnergyPanel.totalCount)`
                let e = g.player.energy;
                abstract_player::energy_use(g, e);
            }
        }
        // :48
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.free_to_play_once),
            Value::Bool(self.upgraded),
            cx.creature(self.p),
            Value::Int(self.energy_on_use as i64),
        ]
    }
}
