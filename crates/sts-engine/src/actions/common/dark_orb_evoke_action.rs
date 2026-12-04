//! Java: com/megacrit/cardcrawl/actions/common/DarkOrbEvokeAction.java   [CALLS(multi)]

use crate::actions::common::attack_damage_random_enemy_action::AttackEffect;
use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::monsters::{self, MonRef, monster_group};
use crate::orbs;

/// `DURATION` = the literal 0.1F of the constructor and of the first-call guard (:15, :36, :42).
const DURATION: f32 = 0.1;

/// `DarkOrbEvokeAction` (a leaf action: `Action::DarkOrbEvoke`).
#[derive(Clone, Debug, PartialEq)]
pub struct DarkOrbEvokeAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:14).
    pub info: DamageInfo,
    /// `boolean muteSfx` (:17).
    pub mute_sfx: bool,
}

impl DarkOrbEvokeAction {
    /// `new DarkOrbEvokeAction(info, effect)` (:19-37).
    pub fn new(g: &mut Game, info: DamageInfo, _effect: AttackEffect) -> Self {
        // :20-30 the weakest monster: of those not dead or escaped, the first with the least
        // `currentHealth` (a later one must be strictly lower).
        let mut weakest_monster: Option<MonRef> = None;
        for m in &g.mons.list {
            if !m.is_dead_or_escaped() {
                match weakest_monster {
                    None => weakest_monster = Some(m.r),
                    Some(w) => {
                        if m.c.hp < g.mons.get(w).c.hp {
                            weakest_monster = Some(m.r);
                        }
                    }
                }
            }
        }
        let mut base = ActionBase::default();
        base.set_values_info(weakest_monster.map(Creature::Monster), &info);
        base.action_type = Some(ActionType::Damage);
        // attackEffect = effect: cosmetic
        base.duration = DURATION;
        DarkOrbEvokeAction {
            base,
            info,
            mute_sfx: false,
        }
    }
}

impl LeafActionClass for DarkOrbEvokeAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for DarkOrbEvokeAction {
    const CLASS: &'static str = "actions.common.DarkOrbEvokeAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 316 instances.
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("info", FieldType::DamageInfo),
        FieldDecl::new("muteSfx", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:40-74).
    fn update(&mut self, g: &mut Game) {
        let thorns = self.info.ty == DamageType::Thorns;
        match self.base.target {
            Some(target) if !self.base.should_cancel_action(g) || thorns => {
                if self.base.duration == DURATION {
                    self.info.output = orbs::apply_lock_on(g, target, self.info.base);
                    if !thorns {
                        let owner = self
                            .info
                            .owner
                            .expect("DamageInfo.owner is dereferenced here in Java");
                        if g.core(owner).is_dying || g.core(owner).half_dead {
                            self.base.is_done = true;
                            return;
                        }
                    }
                    // FlashAtkImgEffect: cosmetic
                }
                self.base.tick_duration();
                if self.base.is_done {
                    // POISON/FIRE tint: cosmetic
                    match target {
                        Creature::Player => abstract_player::damage(g, &mut self.info),
                        Creature::Monster(m) => monsters::damage(g, m, &mut self.info),
                    }
                    if monster_group::are_monsters_basically_dead(g) {
                        game_action_manager::clear_post_combat_actions(g);
                    }
                    // !FAST_MODE → WaitAction(0.1F): FAST_MODE is pinned on.
                }
            }
            _ => self.base.is_done = true,
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info), Value::Bool(self.mute_sfx)]
    }
}
