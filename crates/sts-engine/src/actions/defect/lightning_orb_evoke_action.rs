//! Java: com/megacrit/cardcrawl/actions/defect/LightningOrbEvokeAction.java   [CALLS(single)]

use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::sfx_action::SfxAction;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{self, DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::monsters::monster_group;
use crate::orbs;

/// `LightningOrbEvokeAction` (a leaf action: `Action::LightningOrbEvoke`).
#[derive(Clone, Debug, PartialEq)]
pub struct LightningOrbEvokeAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:17).
    pub info: DamageInfo,
    /// `boolean hitAll` (:18).
    pub hit_all: bool,
}

impl LightningOrbEvokeAction {
    /// `new LightningOrbEvokeAction(info, hitAll)` (:20-25).
    pub fn new(info: DamageInfo, hit_all: bool) -> Self {
        LightningOrbEvokeAction {
            base: ActionBase {
                action_type: Some(ActionType::Damage),
                ..ActionBase::default()
            },
            info,
            // attackEffect = NONE: cosmetic
            hit_all,
        }
    }
}

impl LeafActionClass for LightningOrbEvokeAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for LightningOrbEvokeAction {
    const CLASS: &'static str = "actions.defect.LightningOrbEvokeAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 611 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("info", FieldType::DamageInfo),
        FieldDecl::new("hitAll", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:28-71).
    fn update(&mut self, g: &mut Game) {
        if !self.hit_all {
            // `AbstractDungeon.getRandomMonster()`: `getRandomMonster(null, true,
            // cardRandomRng)` (J:dungeons/AbstractDungeon.java:1730-1732).
            let m = monster_group::get_random_monster_card_random(g, None, true);
            if let Some(m) = m {
                // speedTime (:32-39): the VFXAction's duration, 0 under FAST_MODE
                let target = Creature::Monster(m);
                self.info.output = orbs::apply_lock_on(g, target, self.info.base);
                // DamageAction(m, info, NONE, true): `skipWait`, and FAST_MODE queues no wait
                let a = DamageAction::new(g, Some(target), DamageInfoRef::Owned(self.info));
                add_to_top(g, Action::Damage(a));
                // VFXAction(new LightningEffect(m.drawX, m.drawY), speedTime)
                add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
                // SFXAction("ORB_LIGHTNING_EVOKE")
                add_to_top(g, Action::Sfx(SfxAction::new()));
            }
        } else {
            // speedTime (:47-50): as above
            let matrix = damage_info::create_damage_matrix_orb(g, self.info.base, true, true);
            let a = DamageAllEnemiesAction::new(
                Some(Creature::Player),
                Some(matrix),
                DamageType::Thorns,
                false,
            );
            add_to_top(g, Action::DamageAllEnemies(a));
            // An enhanced-for over the room's monsters (:61-65): a LightningEffect each.
            for i in 0..g.mons.list.len() {
                let m3 = &g.mons.list[i];
                if !m3.is_dead_or_escaped() && !m3.c.half_dead {
                    add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
                }
            }
            add_to_top(g, Action::Sfx(SfxAction::new()));
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info), Value::Bool(self.hit_all)]
    }
}
