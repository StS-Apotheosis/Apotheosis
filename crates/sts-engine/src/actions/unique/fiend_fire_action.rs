//! Java: com/megacrit/cardcrawl/actions/unique/FiendFireAction.java   [CALLS(single)]
//!
//! Java hands the one `info` object to every `DamageAction` it queues; each gets a copy here.
//! That is exact while no damage path writes the object: `AbstractMonster.damage` writes
//! `info.output` only under `IntangiblePlayer`, a power no monster in scope has.

use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::exhaust_action::ExhaustAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::{ACTION_DUR_FAST, ACTION_DUR_XFAST};

#[derive(Clone, Debug, PartialEq)]
pub struct FiendFireAction {
    pub base: ActionBase,
    pub info: DamageInfo,
    pub starting_duration: f32,
}

impl FiendFireAction {
    /// `new FiendFireAction(target, info)` (:15-22). `attackEffect = FIRE`: cosmetic.
    pub fn new(target: Option<Creature>, info: DamageInfo) -> Self {
        let mut base = ActionBase::default();
        base.set_values_info(target, &info);
        base.action_type = Some(ActionType::Wait);
        let starting_duration = ACTION_DUR_FAST;
        base.duration = starting_duration;
        FiendFireAction {
            base,
            info,
            starting_duration,
        }
    }
}

impl ActionClass for FiendFireAction {
    const CLASS: &'static str = "actions.unique.FiendFireAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("info", FieldType::DamageInfo),
        FieldDecl::new("startingDuration", FieldType::Float),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:24-41): one hit and one random exhaust per card in hand, the exhausts on top
    /// of the hits.
    fn update(&mut self, g: &mut Game) {
        let count = g.player.hand.len();
        for _ in 0..count {
            let a = DamageAction::new(g, self.base.target, DamageInfoRef::Owned(self.info));
            add_to_top(g, Action::Damage(a));
        }
        for _ in 0..count {
            // FAST_MODE (:33-34): one random exhaust each, on top of the hits.
            let a = ExhaustAction::with_duration(1, true, true, false, ACTION_DUR_XFAST);
            add_to_top(g, Action::Exhaust(a));
        }
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.damage_info(&self.info),
            Value::f32(self.starting_duration),
        ]
    }
}
