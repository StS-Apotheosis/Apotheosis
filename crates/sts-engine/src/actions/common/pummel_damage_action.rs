//! Java: com/megacrit/cardcrawl/actions/common/PummelDamageAction.java   [CALLS(single)]
//!
//! `single`, not the census's B list: at `TICK` the 0.01F duration runs out on the first call
//! (the census item's own time-free rule is "One call"; the audit sees state change on call 1
//! only), which is also the call that hits.

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{self, add_to_top};
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::monsters::{self, monster_group};

/// `DURATION` = 0.01F (:14).
const DURATION: f32 = 0.01;

#[derive(Clone, Debug, PartialEq)]
pub struct PummelDamageAction {
    pub base: ActionBase,
    pub info: DamageInfo,
}

impl PummelDamageAction {
    /// `new PummelDamageAction(target, info)` (:17-23). `attackEffect` (BLUNT_LIGHT) is
    /// cosmetic.
    pub fn new(target: Option<Creature>, info: DamageInfo) -> Self {
        let mut base = ActionBase::default();
        base.set_values_info(target, &info);
        base.action_type = Some(ActionType::Damage);
        base.duration = DURATION;
        PummelDamageAction { base, info }
    }
}

impl ActionClass for PummelDamageAction {
    const CLASS: &'static str = "actions.common.PummelDamageAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("info", FieldType::DamageInfo)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-56).
    fn update(&mut self, g: &mut Game) {
        let target = self.base.target;
        if self.base.duration == DURATION
            && let Some(t) = target
            && g.core(t).hp > 0
        {
            let owner = self
                .info
                .owner
                .expect("DamageInfo.owner is dereferenced here in Java");
            if self.info.ty != DamageType::Thorns && g.core(owner).is_dying {
                self.base.is_done = true;
                return;
            }
            // FlashAtkImgEffect (jittered by MathUtils.random): cosmetic
        }
        self.base.tick_duration();
        if self.base.is_done
            && let Some(t) = target
            && g.core(t).hp > 0
        {
            // `target.damage(info)` may write the info object (IntangiblePlayer): it is ours.
            match t {
                Creature::Player => abstract_player::damage(g, &mut self.info),
                Creature::Monster(m) => monsters::damage(g, m, &mut self.info),
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
            // WaitAction(0.1F), not gated on FAST_MODE (:50).
            add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
        }
        if target.is_none() {
            self.base.is_done = true;
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info)]
    }
}
