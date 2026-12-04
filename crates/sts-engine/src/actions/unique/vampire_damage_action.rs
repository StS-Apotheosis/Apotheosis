//! Java: com/megacrit/cardcrawl/actions/unique/VampireDamageAction.java   [CALLS(multi)]
//!
//! Shelled Parasite's Suck (Act 2): no Act-1 content queues it, so no campaign reaches it; ported
//! with track X (M3) and pinned by `tests/it/m3_colorless.rs`. The hit lands when the 0.5 s
//! duration runs out; the damage the target took heals the source (`HealAction` on top, a
//! `WaitAction(0.1F)` above it).

use crate::actions::common::heal_action::HealAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{self, add_to_top};
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::{self, monster_group};

#[derive(Clone, Debug, PartialEq)]
pub struct VampireDamageAction {
    pub base: ActionBase,
    pub info: DamageInfo,
}

impl VampireDamageAction {
    /// `new VampireDamageAction(target, info, effect)` (:14-19): `setValues(target, info)` (the
    /// 0.5 s duration), DAMAGE; `attackEffect` is cosmetic.
    pub fn new(target: Option<Creature>, info: DamageInfo) -> Self {
        let mut base = ActionBase::default();
        base.set_values_info(target, &info);
        base.action_type = Some(ActionType::Damage);
        VampireDamageAction { base, info }
    }
}

impl ActionClass for VampireDamageAction {
    const CLASS: &'static str = "actions.unique.VampireDamageAction";
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("info", FieldType::DamageInfo)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:21-39).
    fn update(&mut self, g: &mut Game) {
        // :23-25 FlashAtkImgEffect at the first call: cosmetic
        self.base.tick_duration();
        if self.base.is_done {
            let t = self
                .base
                .target
                .expect("VampireDamageAction dereferences its target");
            // `target.damage(info)` may write the info object (IntangiblePlayer): it is ours.
            match t {
                Creature::Player => abstract_player::damage(g, &mut self.info),
                Creature::Monster(m) => monsters::damage(g, m, &mut self.info),
            }
            let taken = g.core(t).last_damage_taken;
            if taken > 0 {
                let src = self.base.source;
                add_to_top(g, Action::Heal(HealAction::new(src, src, taken)));
                add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info)]
    }
}
