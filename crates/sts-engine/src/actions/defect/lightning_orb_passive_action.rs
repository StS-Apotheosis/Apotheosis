//! Java: com/megacrit/cardcrawl/actions/defect/LightningOrbPassiveAction.java   [CALLS(single)]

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
use crate::orbs::{self, Orb};

/// `LightningOrbPassiveAction` (a leaf action: `Action::LightningOrbPassive`).
#[derive(Clone, Debug, PartialEq)]
pub struct LightningOrbPassiveAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:18).
    pub info: DamageInfo,
    /// `AbstractOrb orb` (:19).
    pub orb: Option<Orb>,
    /// `boolean hitAll` (:20).
    pub hit_all: bool,
}

impl LightningOrbPassiveAction {
    /// `new LightningOrbPassiveAction(info, orb, hitAll)` (:22-28).
    pub fn new(info: DamageInfo, orb: Orb, hit_all: bool) -> Self {
        LightningOrbPassiveAction {
            base: ActionBase {
                action_type: Some(ActionType::Damage),
                ..ActionBase::default()
            },
            info,
            // The orb by value where Java holds the object (`orbs` module docs): the action
            // reads it for the flare effect alone, and it is the slot's orb as it was when the
            // passive was queued.
            orb: Some(orb),
            // attackEffect = NONE: cosmetic
            hit_all,
        }
    }
}

impl LeafActionClass for LightningOrbPassiveAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for LightningOrbPassiveAction {
    const CLASS: &'static str = "actions.defect.LightningOrbPassiveAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 1400 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("info", FieldType::DamageInfo),
        FieldDecl::new("orb", FieldType::Orb),
        FieldDecl::new("hitAll", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:31-76).
    fn update(&mut self, g: &mut Game) {
        if !self.hit_all {
            // `AbstractDungeon.getRandomMonster()`: `getRandomMonster(null, true,
            // cardRandomRng)` (J:dungeons/AbstractDungeon.java:1730-1732).
            let m = monster_group::get_random_monster_card_random(g, None, true);
            if let Some(m) = m {
                // speedTime (:34-37): the VFXActions' duration, 0 under FAST_MODE
                let target = Creature::Monster(m);
                self.info.output = orbs::apply_lock_on(g, target, self.info.base);
                // DamageAction(m, info, NONE, true): `skipWait`, and FAST_MODE queues no wait
                let a = DamageAction::new(g, Some(target), DamageInfoRef::Owned(self.info));
                add_to_top(g, Action::Damage(a));
                // VFXAction(new LightningEffect(m.drawX, m.drawY), speedTime)
                add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
                // SFXAction("ORB_LIGHTNING_EVOKE")
                add_to_top(g, Action::Sfx(SfxAction::new()));
                if self.orb.is_some() {
                    // VFXAction(new OrbFlareEffect(this.orb, LIGHTNING), speedTime)
                    add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
                }
            }
        } else {
            // speedTime (:50-53): as above
            let matrix = damage_info::create_damage_matrix_orb(g, self.info.base, true, true);
            let a = DamageAllEnemiesAction::new(
                Some(Creature::Player),
                Some(matrix),
                DamageType::Thorns,
                false,
            );
            add_to_top(g, Action::DamageAllEnemies(a));
            // An enhanced-for over the room's monsters (:64-68): a LightningEffect each.
            for i in 0..g.mons.list.len() {
                let m3 = &g.mons.list[i];
                if !m3.is_dead_or_escaped() && !m3.c.half_dead {
                    add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
                }
            }
            add_to_top(g, Action::Sfx(SfxAction::new()));
            if self.orb.is_some() {
                // VFXAction(new OrbFlareEffect(this.orb, LIGHTNING), speedTime)
                add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
            }
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.damage_info(&self.info),
            Value::opt(self.orb.as_ref(), |o| cx.orb(o)),
            Value::Bool(self.hit_all),
        ]
    }
}
