//! Java: com/megacrit/cardcrawl/actions/watcher/WallopAction.java   [CALLS(multi)]

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{self, add_to_top};
use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::monsters::{self, monster_group};

/// `WallopAction` (a leaf action: `Action::Wallop`).
#[derive(Clone, Debug, PartialEq)]
pub struct WallopAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:15).
    pub info: DamageInfo,
}

impl WallopAction {
    /// `new WallopAction(target, info)` (:17-23).
    pub fn new(target: Option<Creature>, info: DamageInfo) -> Self {
        let mut base = ActionBase::default();
        // :19 setValues(target, info) (the 0.5 s duration, overwritten below)
        base.set_values_info(target, &info);
        base.action_type = Some(ActionType::Damage);
        // :21-22 startDuration = Settings.ACTION_DUR_FAST; duration = startDuration
        base.start_duration = ACTION_DUR_FAST;
        base.duration = base.start_duration;
        WallopAction { base, info }
    }
}

impl LeafActionClass for WallopAction {
    /// Everything it creates (GainBlockAction, the cosmetic VFXAction and WaitAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for WallopAction {
    const CLASS: &'static str = "actions.watcher.WallopAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 53 instances.
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("info", FieldType::DamageInfo)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:26-48).
    fn update(&mut self, g: &mut Game) {
        if self.base.should_cancel_action(g) {
            self.base.is_done = true;
            return;
        }
        self.base.tick_duration();
        if self.base.is_done {
            // :31 FlashAtkImgEffect: cosmetic
            let t = self
                .base
                .target
                .expect("not cancelled, so the target exists");
            // `target.damage(info)` may write the info object: it is ours.
            match t {
                Creature::Player => abstract_player::damage(g, &mut self.info),
                Creature::Monster(m) => monsters::damage(g, m, &mut self.info),
            }
            let taken = g.core(t).last_damage_taken;
            if taken > 0 {
                let src = self.base.source;
                add_to_top(
                    g,
                    Action::GainBlock(GainBlockAction::with_target(src, taken)),
                );
                // :35-37 the VFXAction of WallopEffect (a monster's hb is never null)
                add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            } else {
                // WaitAction(0.1F)
                add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
            }
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info)]
    }
}
