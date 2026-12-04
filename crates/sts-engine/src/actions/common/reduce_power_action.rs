//! Java: com/megacrit/cardcrawl/actions/common/ReducePowerAction.java   [CALLS(first)]

use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cov;
use crate::coverage::{self, Cov};
use crate::creature::{Creature, get_power};
use crate::dungeons::abstract_dungeon::on_modify_power;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::powers::{self, PowerRef};

#[derive(Clone, Debug, PartialEq)]
pub struct ReducePowerAction {
    pub base: ActionBase,
    pub power_id: Option<PowerId>,
    pub power_instance: Option<PowerRef>,
}

impl ReducePowerAction {
    fn base_for(target: Option<Creature>, source: Option<Creature>, amount: i32) -> ActionBase {
        let mut base = ActionBase::default();
        base.set_values(target, source, amount);
        // FAST_MODE
        base.duration = ACTION_DUR_XFAST;
        base.start_duration = ACTION_DUR_XFAST;
        base.action_type = Some(ActionType::ReducePower);
        base
    }

    /// `new ReducePowerAction(target, source, String power, amount)` (:17-27).
    pub fn by_id(
        target: Option<Creature>,
        source: Option<Creature>,
        power: PowerId,
        amount: i32,
    ) -> Self {
        ReducePowerAction {
            base: Self::base_for(target, source, amount),
            power_id: Some(power),
            power_instance: None,
        }
    }

    /// `new ReducePowerAction(target, source, AbstractPower powerInstance, amount)` (:29-39).
    pub fn by_instance(
        target: Option<Creature>,
        source: Option<Creature>,
        power: PowerRef,
        amount: i32,
    ) -> Self {
        ReducePowerAction {
            base: Self::base_for(target, source, amount),
            power_id: None,
            power_instance: Some(power),
        }
    }
}

impl ActionClass for ReducePowerAction {
    const CLASS: &'static str = "actions.common.ReducePowerAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("powerID", FieldType::String),
        FieldDecl::new("powerInstance", FieldType::Power),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:41-62).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == self.base.start_duration {
            let target = self
                .base
                .target
                .expect("ReducePowerAction dereferences its target");
            let reduce_me = if let Some(id) = self.power_id {
                get_power(g, target, id)
            } else {
                self.power_instance
            };
            if let Some(r) = reduce_me {
                if coverage::COMPILED && g.powers[r].id == PowerId::Artifact {
                    // Coverage (M1 plan §3): Artifact's `onSpecificTrigger` is its only Reduce.
                    if self.base.amount < g.powers[r].amount {
                        cov!(g, Cov::ArtifactReducedKept);
                    } else {
                        cov!(g, Cov::ArtifactReduceRemoves);
                    }
                }
                if self.base.amount < g.powers[r].amount {
                    powers::reduce_power(g, r, self.base.amount);
                    powers::update_description(g, r);
                    on_modify_power(g);
                } else {
                    let a = RemoveSpecificPowerAction::by_instance(
                        self.base.target,
                        self.base.source,
                        r,
                    );
                    add_to_top(g, Action::RemoveSpecificPower(a));
                }
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::opt(self.power_id, |id| Value::str(id.java_id())),
            Value::opt(self.power_instance, |p| cx.power(p)),
        ]
    }

    /// The power instance's card-valued fields (canonical traversal step 4: inside a `power`
    /// field).
    fn visit_cards(&self, g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(p) = self.power_instance {
            powers::visit_f_cards(&g.powers[p].data, v);
        }
    }
}
