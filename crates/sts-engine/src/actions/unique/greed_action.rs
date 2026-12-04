//! Java: com/megacrit/cardcrawl/actions/unique/GreedAction.java   [CALLS(first)]
//!
//! Hand of Greed's hit: a kill (`isDying` or `currentHealth <= 0`, not half dead, not a Minion)
//! gives the player `increaseGold` gold (`gainGold`: Java int arithmetic, `wrapping_add`).

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::monsters::{self, monster_group};

/// `DURATION` = 0.1F (:14).
const DURATION: f32 = 0.1;

#[derive(Clone, Debug, PartialEq)]
pub struct GreedAction {
    pub base: ActionBase,
    pub increase_gold: i32,
    pub info: DamageInfo,
}

impl GreedAction {
    /// `new GreedAction(target, info, goldAmount)` (:16-22): `setValues(target, info)`, DAMAGE,
    /// duration 0.1F.
    pub fn new(target: Option<Creature>, info: DamageInfo, gold_amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values_info(target, &info);
        base.action_type = Some(ActionType::Damage);
        base.duration = DURATION;
        GreedAction {
            base,
            increase_gold: gold_amount,
            info,
        }
    }
}

impl ActionClass for GreedAction {
    const CLASS: &'static str = "actions.unique.GreedAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("increaseGold", FieldType::Int),
        FieldDecl::new("info", FieldType::DamageInfo),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:24-44). No `shouldCancelAction`, as FeedAction's. The target is cast to
    /// `AbstractMonster` for `isDying` (:29). The `GainPennyEffect`s (one per coin, :32-35) are
    /// cosmetic: their owner, the action's source, is the player, who gets no coin from them
    /// (J:vfx/GainPennyEffect.java:96-98 pays only a monster owner).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == DURATION
            && let Some(t) = self.base.target
        {
            // FlashAtkImgEffect: cosmetic
            // `target.damage(info)` may write the info object (IntangiblePlayer): it is ours.
            match t {
                Creature::Player => abstract_player::damage(g, &mut self.info),
                Creature::Monster(m) => monsters::damage(g, m, &mut self.info),
            }
            let m = t
                .monster()
                .expect("GreedAction casts its target to AbstractMonster");
            let k = &g.mons.get(m).c;
            if (k.is_dying || k.hp <= 0) && !k.half_dead && !has_power(g, t, PowerId::Minion) {
                abstract_player::gain_gold(g, self.increase_gold);
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Int(self.increase_gold as i64),
            cx.damage_info(&self.info),
        ]
    }
}
