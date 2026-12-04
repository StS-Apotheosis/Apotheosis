//! Java: com/megacrit/cardcrawl/actions/defect/FissionAction.java   [CALLS(first)]

use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::defect::evoke_all_orbs_action::EvokeAllOrbsAction;
use crate::actions::defect::remove_all_orbs_action::RemoveAllOrbsAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_XFAST;

/// `FissionAction` (a leaf action: `Action::Fission`).
#[derive(Clone, Debug, PartialEq)]
pub struct FissionAction {
    pub base: ActionBase,
    /// `boolean upgraded` (:10).
    pub upgraded: bool,
}

impl FissionAction {
    /// `new FissionAction(upgraded)` (:12-16).
    pub fn new(upgraded: bool) -> Self {
        FissionAction {
            base: ActionBase {
                duration: ACTION_DUR_XFAST,
                action_type: Some(ActionType::Energy),
                ..ActionBase::default()
            },
            upgraded,
        }
    }
}

impl LeafActionClass for FissionAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for FissionAction {
    const CLASS: &'static str = "actions.defect.FissionAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 104 instances.
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("upgraded", FieldType::Bool)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:19-32).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_XFAST {
            let orb_count = abstract_player::filled_orb_count(g);
            let a = DrawCardAction::new(g, Some(Creature::Player), orb_count, false);
            add_to_top(g, Action::DrawCard(a));
            add_to_top(g, Action::GainEnergy(GainEnergyAction::new(orb_count)));
            if self.upgraded {
                add_to_top(g, Action::EvokeAllOrbs(EvokeAllOrbsAction::new()));
            } else {
                add_to_top(g, Action::RemoveAllOrbs(RemoveAllOrbsAction::new()));
            }
        }
        self.base.tick_duration();
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Bool(self.upgraded)]
    }
}
