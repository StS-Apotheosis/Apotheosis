//! Java: com/megacrit/cardcrawl/actions/unique/HeelHookAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::PowerId;

/// `HeelHookAction` (a leaf action: `Action::HeelHook`).
#[derive(Clone, Debug, PartialEq)]
pub struct HeelHookAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:12).
    pub info: DamageInfo,
}

impl HeelHookAction {
    /// `new HeelHookAction(target, info)` (:14-18).
    pub fn new(target: Option<Creature>, info: DamageInfo) -> Self {
        // BLOCK, the target, no `setValues`.
        let base = ActionBase {
            action_type: Some(ActionType::Block),
            target,
            ..ActionBase::default()
        };
        HeelHookAction { base, info }
    }
}

impl LeafActionClass for HeelHookAction {
    /// Ported in full.
    const PORTED: bool = true;
}

impl ActionClass for HeelHookAction {
    const CLASS: &'static str = "actions.unique.HeelHookAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 54 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("info", FieldType::DamageInfo)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:21-29).
    fn update(&mut self, g: &mut Game) {
        let target = self.base.target;
        // :22, a Weakened target: draw 1 and gain 1 energy after the hit (both to the top).
        if target.is_some_and(|t| has_power(g, t, PowerId::Weakened)) {
            let a = DrawCardAction::new(g, Some(Creature::Player), 1, false);
            add_to_top(g, Action::DrawCard(a));
            add_to_top(g, Action::GainEnergy(GainEnergyAction::new(1)));
        }
        // :27, attackEffect BLUNT_HEAVY: cosmetic. Java hands on the same `DamageInfo`
        // object; this action is done before the damage writes it.
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(self.info));
        add_to_top(g, Action::Damage(a));
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info)]
    }
}
