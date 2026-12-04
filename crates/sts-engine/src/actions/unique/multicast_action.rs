//! Java: com/megacrit/cardcrawl/actions/unique/MulticastAction.java   [CALLS(single)]

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::evoke_orb_action::EvokeOrbAction;
use crate::actions::defect::evoke_without_removing_orb_action::EvokeWithoutRemovingOrbAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player::{self, has_relic};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;

/// `MulticastAction` (a leaf action: `Action::Multicast`).
#[derive(Clone, Debug, PartialEq)]
pub struct MulticastAction {
    pub base: ActionBase,
    /// `boolean freeToPlayOnce` (:13).
    pub free_to_play_once: bool,
    /// `AbstractPlayer p` (:14).
    pub p: Option<Creature>,
    /// `int energyOnUse` (:15).
    pub energy_on_use: i32,
    /// `boolean upgraded` (:16).
    pub upgraded: bool,
}

impl MulticastAction {
    /// `new MulticastAction(p, energyOnUse, upgraded, freeToPlayOnce)` (:18-25).
    pub fn new(
        p: Option<Creature>,
        energy_on_use: i32,
        upgraded: bool,
        free_to_play_once: bool,
    ) -> Self {
        MulticastAction {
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

impl LeafActionClass for MulticastAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for MulticastAction {
    const CLASS: &'static str = "actions.unique.MulticastAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 63 instances.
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

    /// `update()` (:28-58).
    fn update(&mut self, g: &mut Game) {
        if abstract_player::has_orb(g) {
            // `EnergyPanel.totalCount`
            let mut effect = g.player.energy;
            if self.energy_on_use != -1 {
                effect = self.energy_on_use;
            }
            if has_relic(g, RelicId::ChemicalX) {
                // A Java int `+=`: wraps at i32::MAX (a spec's energy can be that large).
                effect = effect.wrapping_add(2);
                // getRelic("Chemical X").flash(): cosmetic
            }
            if self.upgraded {
                effect = effect.wrapping_add(1);
            }
            if effect > 0 {
                for _ in 0..effect - 1 {
                    let a = EvokeWithoutRemovingOrbAction::new(1);
                    add_to_bottom(g, Action::EvokeWithoutRemovingOrb(a));
                }
                // AnimateOrbAction(1): a cosmetic placeholder holds its queue slot.
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateOrb));
                add_to_bottom(g, Action::EvokeOrb(EvokeOrbAction::new(1)));
                if !self.free_to_play_once {
                    // `p.energy.use(EnergyPanel.totalCount)`
                    let e = g.player.energy;
                    abstract_player::energy_use(g, e);
                }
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
