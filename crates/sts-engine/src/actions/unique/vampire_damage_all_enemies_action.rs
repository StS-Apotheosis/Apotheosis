//! Java: com/megacrit/cardcrawl/actions/unique/VampireDamageAllEnemiesAction.java
//! [CALLS(multi)]
//!
//! Like `DamageAllEnemiesAction`, it holds a copy of the card's `multiDamage` array, which Java
//! never writes in place (see that module).

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::{MultiDamage, int_list};
use crate::actions::common::heal_action::HealAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{self, add_to_bottom, add_to_top};
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::monsters::{self, monster_group};

#[derive(Clone, Debug, PartialEq)]
pub struct VampireDamageAllEnemiesAction {
    pub base: ActionBase,
    /// The public `int[] damage`.
    pub damage: MultiDamage,
}

impl VampireDamageAllEnemiesAction {
    /// `new VampireDamageAllEnemiesAction(source, amount, type, effect)` (:19-26):
    /// `setValues(null, source, amount[0])`. `attackEffect` is cosmetic.
    pub fn new(g: &Game, source: Option<Creature>, amount: MultiDamage, ty: DamageType) -> Self {
        let mut base = ActionBase::default();
        base.set_values(None, source, g.damage_arrays.get(amount)[0]);
        base.action_type = Some(ActionType::Damage);
        base.damage_type = Some(ty);
        base.duration = ACTION_DUR_FAST;
        VampireDamageAllEnemiesAction {
            base,
            damage: amount,
        }
    }
}

impl ActionClass for VampireDamageAllEnemiesAction {
    const CLASS: &'static str = "actions.unique.VampireDamageAllEnemiesAction";
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("damage", FieldType::IntList)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:28-99).
    fn update(&mut self, g: &mut Game) {
        // :30-61 `duration == ACTION_DUR_FAST` → a FlashAtkImgEffect per live monster: cosmetic
        self.base.tick_duration();
        if self.base.is_done {
            // :65-67 `p.onDamageAllEnemies(damage)` for the player's powers: no power class
            // overrides it (J:powers/AbstractPower.java:274-275 is empty).
            let mut heal_amount = 0i32;
            // An indexed loop over `monsters`, re-reading its size (:71-83).
            let mut i = 0;
            while i < g.mons.list.len() {
                let m = g.mons.list[i].r;
                let c = &g.mons.get(m).c;
                if !c.is_dying && c.hp > 0 && !c.is_escaping {
                    let ty = self
                        .base
                        .damage_type
                        .expect("every caller passes a damage type");
                    let d = g.damage_arrays.get(self.damage)[i];
                    let mut info = DamageInfo::new(self.base.source, d, ty);
                    monsters::damage(g, m, &mut info);
                    let taken = g.mons.get(m).c.last_damage_taken;
                    if taken > 0 {
                        heal_amount += taken;
                        let mut j = 0;
                        while j < taken / 2 && j < 10 {
                            // VFXAction(FlyingOrbEffect)
                            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                            j += 1;
                        }
                    }
                }
                i += 1;
            }
            if heal_amount > 0 {
                // !FAST_MODE → WaitAction(0.3F): FAST_MODE is pinned on.
                let src = self.base.source;
                add_to_bottom(g, Action::Heal(HealAction::new(src, src, heal_amount)));
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
            // WaitAction(0.1F), not gated on FAST_MODE (:97).
            add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![int_list(cx, Some(self.damage))]
    }
}
