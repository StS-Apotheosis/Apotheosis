//! Java: com/megacrit/cardcrawl/actions/common/RemoveSpecificPowerAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::creature::{Creature, get_power, is_dead_or_escaped};
use crate::dungeons::abstract_dungeon::on_modify_power;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{self, PowerRef};

/// `DURATION` = 0.1F (:15).
const DURATION: f32 = 0.1;

#[derive(Clone, Debug, PartialEq)]
pub struct RemoveSpecificPowerAction {
    pub base: ActionBase,
    pub power_to_remove: Option<PowerId>,
    pub power_instance: Option<PowerRef>,
}

impl RemoveSpecificPowerAction {
    /// `setValues(target, source, this.amount)` (the field is still 0), DEBUFF, 0.1F.
    fn base_for(target: Option<Creature>, source: Option<Creature>) -> ActionBase {
        let mut base = ActionBase::default();
        base.set_values(target, source, 0);
        base.action_type = Some(ActionType::Debuff);
        base.duration = DURATION;
        base
    }

    /// `new RemoveSpecificPowerAction(target, source, String powerToRemove)` (:17-22).
    pub fn by_id(target: Option<Creature>, source: Option<Creature>, power: PowerId) -> Self {
        RemoveSpecificPowerAction {
            base: Self::base_for(target, source),
            power_to_remove: Some(power),
            power_instance: None,
        }
    }

    /// `new RemoveSpecificPowerAction(target, source, AbstractPower powerInstance)` (:24-29).
    pub fn by_instance(
        target: Option<Creature>,
        source: Option<Creature>,
        power: PowerRef,
    ) -> Self {
        RemoveSpecificPowerAction {
            base: Self::base_for(target, source),
            power_to_remove: None,
            power_instance: Some(power),
        }
    }
}

impl ActionClass for RemoveSpecificPowerAction {
    const CLASS: &'static str = "actions.common.RemoveSpecificPowerAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("powerToRemove", FieldType::String),
        FieldDecl::new("powerInstance", FieldType::Power),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:31-63).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == DURATION {
            let target = self
                .base
                .target
                .expect("RemoveSpecificPowerAction dereferences its target");
            if is_dead_or_escaped(g, target) {
                self.base.is_done = true;
                return;
            }
            let remove_me = if let Some(id) = self.power_to_remove {
                get_power(g, target, id)
            } else if let Some(p) = self.power_instance
                && g.core(target).powers.contains(&p)
            {
                Some(p)
            } else {
                None
            };
            if let Some(r) = remove_me {
                // PowerExpireTextEffect: cosmetic
                powers::on_remove(g, r);
                let list = &mut g.core_mut(target).powers;
                if let Some(i) = list.iter().position(|&x| x == r) {
                    list.remove(i);
                }
                on_modify_power(g);
                // :54-56 every orb's `updateDescription()`, with or without Focus: this is
                // what takes a removed Focus out of the orbs' amounts. No slots, no call.
                for slot in 0..g.player.orbs.len() {
                    crate::orbs::update_description(g, slot);
                }
            } else {
                self.base.duration = 0.0;
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::opt(self.power_to_remove, |id| Value::str(id.java_id())),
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
