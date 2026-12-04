//! Java: com/megacrit/cardcrawl/actions/common/DamageAllEnemiesAction.java   [CALLS(multi)]
//!
//! The `int[] damage` it receives is the card's `multiDamage` array object (Cleave,
//! Thunderclap, WhirlwindAction). Java never writes that array in place:
//! `AbstractCard.applyPowers`/`calculateCardDamage` assign a new array each time
//! (J:cards/AbstractCard.java:2804, 2943), no power overrides `onDamageAllEnemies`, and this
//! class only reads it. So the action holds a copy of the card's array ([`MultiDamage`], a handle
//! into `Game::damage_arrays`: no allocation), which is indistinguishable from the shared object.

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, create_damage_matrix};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ui_consts::{ACTION_DUR_FAST, ACTION_DUR_XFAST};
use crate::monsters::{self, monster_group};

pub use crate::damage_arrays::MultiDamage;

/// The canonical `int_list` value of a Java `int[]` field (null for a null array).
pub fn int_list(cx: &DumpCx<'_>, v: Option<MultiDamage>) -> Value {
    Value::opt(v.as_ref(), |&v| {
        Value::Arr(
            cx.g.damage_arrays
                .get(v)
                .iter()
                .map(|&d| Value::Int(d as i64))
                .collect(),
        )
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct DamageAllEnemiesAction {
    pub base: ActionBase,
    /// The public `int[] damage` (`None` while it is null: the `baseDamage` constructor until the
    /// first call).
    pub damage: Option<MultiDamage>,
    pub base_damage: i32,
    pub first_frame: bool,
    pub utilize_base_damage: bool,
}

impl DamageAllEnemiesAction {
    /// `new DamageAllEnemiesAction(source, amount, type, effect, isFast)` (:20-31); the
    /// four-argument form (:33-35) passes `isFast = false`. No `setValues`: `target` stays null
    /// and `amount` 0. `attackEffect` is cosmetic.
    pub fn new(
        source: Option<Creature>,
        amount: Option<MultiDamage>,
        ty: DamageType,
        is_fast: bool,
    ) -> Self {
        let base = ActionBase {
            source,
            action_type: Some(ActionType::Damage),
            damage_type: Some(ty),
            duration: if is_fast {
                ACTION_DUR_XFAST
            } else {
                ACTION_DUR_FAST
            },
            ..ActionBase::default()
        };
        DamageAllEnemiesAction {
            base,
            damage: amount,
            base_damage: 0,
            first_frame: true,
            utilize_base_damage: false,
        }
    }

    /// `new DamageAllEnemiesAction(player, baseDamage, type, effect)` (:37-41): the matrix is
    /// built on the first call.
    pub fn with_base_damage(base_damage: i32, ty: DamageType) -> Self {
        let mut a = Self::new(Some(Creature::Player), None, ty, false);
        a.base_damage = base_damage;
        a.utilize_base_damage = true;
        a
    }
}

impl ActionClass for DamageAllEnemiesAction {
    const CLASS: &'static str = "actions.common.DamageAllEnemiesAction";
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("damage", FieldType::IntList),
        FieldDecl::new("baseDamage", FieldType::Int),
        FieldDecl::new("firstFrame", FieldType::Bool),
        FieldDecl::new("utilizeBaseDamage", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:43-113).
    fn update(&mut self, g: &mut Game) {
        if self.first_frame {
            // :46-47 playedMusic, temp: only the FlashAtkImgEffect loop below reads them.
            if self.utilize_base_damage {
                self.damage = Some(create_damage_matrix(g, self.base_damage, false));
            }
            // :52-78 a FlashAtkImgEffect per live monster: cosmetic
            self.first_frame = false;
        }
        self.base.tick_duration();
        if self.base.is_done {
            // :85-87 `p.onDamageAllEnemies(damage)` for the player's powers: no power class
            // overrides it (J:powers/AbstractPower.java:274-275 is empty).
            let temp = g.mons.list.len();
            // An indexed loop over `monsters` (:91-103).
            for i in 0..temp {
                let m = g.mons.list[i].r;
                if !g.mons.get(m).is_dead_or_escaped() {
                    // POISON/FIRE tint: cosmetic
                    let d = g.damage_arrays.get(
                        self.damage
                            .expect("DamageAllEnemiesAction dereferences its damage array"),
                    )[i];
                    let ty = self
                        .base
                        .damage_type
                        .expect("every caller passes a damage type");
                    let mut info = DamageInfo::new(self.base.source, d, ty);
                    monsters::damage(g, m, &mut info);
                }
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
            // !FAST_MODE → WaitAction: FAST_MODE is pinned on.
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            int_list(cx, self.damage),
            Value::Int(self.base_damage as i64),
            Value::Bool(self.first_frame),
            Value::Bool(self.utilize_base_damage),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/DamageAllEnemiesAction.java:37-50;
    //! J:cards/DamageInfo.java:149-162): the `baseDamage` constructor (no ported caller yet)
    //! builds its matrix on the first call through `DamageInfo.applyPowers`, and a pure matrix
    //! skips it.

    use super::*;
    use crate::actions::Action;
    use crate::cards::damage_info;
    use crate::generated::ids::EncounterId;
    use crate::powers::vulnerable_power;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn base_damage_constructor_builds_the_matrix_on_the_first_call() {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        let m = g.mons.list[0].r;
        let v = vulnerable_power::new(&mut g, Creature::Monster(m), 1, false);
        let v = g.powers.alloc(v);
        g.mons.get_mut(m).c.powers.push(v);
        let mut want = DamageInfo::normal(Some(Creature::Player), 10);
        damage_info::apply_powers(&g, &mut want, Creature::Player, Creature::Monster(m));
        assert_ne!(want.output, 10, "Vulnerable changes the output");
        let pure = create_damage_matrix(&mut g, 10, true);
        assert_eq!(
            g.damage_arrays.get(pure),
            &[10],
            "pure damage skips applyPowers"
        );
        let hp = g.mons.get(m).c.hp;
        let mut a = Action::DamageAllEnemies(DamageAllEnemiesAction::with_base_damage(
            10,
            DamageType::Normal,
        ));
        a.update(&mut g);
        let Action::DamageAllEnemies(d) = &a else {
            unreachable!()
        };
        assert_eq!(g.damage_arrays.get(d.damage.unwrap()), &[want.output]);
        assert!(!d.first_frame);
        while !a.is_done() {
            a.update(&mut g);
        }
        assert_eq!(g.mons.get(m).c.hp, hp - want.output);
    }
}
