//! Java: com/megacrit/cardcrawl/actions/unique/DropkickAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::PowerId;

#[derive(Clone, Debug, PartialEq)]
pub struct DropkickAction {
    pub base: ActionBase,
    /// The `DamageInfo` object, handed on to the `DamageAction` it queues (Java shares the
    /// object; this action is done by the time the damage writes it).
    pub info: DamageInfo,
}

impl DropkickAction {
    /// `new DropkickAction(target, info)` (:14-18): BLOCK, the target, no `setValues`.
    pub fn new(target: Option<Creature>, info: DamageInfo) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Block),
            target,
            ..ActionBase::default()
        };
        DropkickAction { base, info }
    }
}

impl ActionClass for DropkickAction {
    const CLASS: &'static str = "actions.unique.DropkickAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("info", FieldType::DamageInfo)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:20-29): with a Vulnerable target, draw 1 and gain 1 energy after the hit.
    fn update(&mut self, g: &mut Game) {
        let target = self.base.target;
        if target.is_some_and(|t| has_power(g, t, PowerId::Vulnerable)) {
            let a = DrawCardAction::new(g, Some(Creature::Player), 1, false);
            add_to_top(g, Action::DrawCard(a));
            add_to_top(g, Action::GainEnergy(GainEnergyAction::new(1)));
        }
        // attackEffect BLUNT_HEAVY: cosmetic
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(self.info));
        add_to_top(g, Action::Damage(a));
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info)]
    }
}
