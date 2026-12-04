//! Java: com/megacrit/cardcrawl/actions/unique/FeedAction.java   [CALLS(first)]

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::{self, Creature, has_power};
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::monsters::{self, monster_group};

/// `DURATION` = 0.1F (:15).
const DURATION: f32 = 0.1;

#[derive(Clone, Debug, PartialEq)]
pub struct FeedAction {
    pub base: ActionBase,
    pub increase_hp_amount: i32,
    pub info: DamageInfo,
}

impl FeedAction {
    /// `new FeedAction(target, info, maxHPAmount)` (:17-23).
    pub fn new(target: Option<Creature>, info: DamageInfo, max_hp_amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values_info(target, &info);
        base.action_type = Some(ActionType::Damage);
        base.duration = DURATION;
        FeedAction {
            base,
            increase_hp_amount: max_hp_amount,
            info,
        }
    }
}

impl ActionClass for FeedAction {
    const CLASS: &'static str = "actions.unique.FeedAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("increaseHpAmount", FieldType::Int),
        FieldDecl::new("info", FieldType::DamageInfo),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-43). No `shouldCancelAction`: the hit lands whatever the target's state
    /// (the monster's `damage` itself ignores a dying target), and a kill (`isDying` or
    /// `currentHealth <= 0`, not half dead, not a Minion) raises the player's max HP.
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
                .expect("FeedAction casts its target to AbstractMonster");
            let k = &g.mons.get(m).c;
            if (k.is_dying || k.hp <= 0) && !k.half_dead && !has_power(g, t, PowerId::Minion) {
                let n = self.increase_hp_amount;
                creature::increase_max_hp(g, Creature::Player, n, false);
                // Donu: the DONUT achievement, not modelled
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Int(self.increase_hp_amount as i64),
            cx.damage_info(&self.info),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/FeedAction.java:25-43): a Minion kill raises nothing (no
    //! Act 1 monster is a Minion); a kill of anything else raises max HP and heals the same
    //! amount (J:core/AbstractCreature.java:214-224).

    use super::*;
    use crate::actions::Action;
    use crate::generated::enums::DamageType;
    use crate::generated::ids::EncounterId;
    use crate::powers::Power;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn kill_with_feed(minion: bool) -> (i32, i32, i32, i32) {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        let m = g.mons.list[0].r;
        if minion {
            let p = g
                .powers
                .alloc(Power::base(PowerId::Minion, Creature::Monster(m)));
            g.mons.get_mut(m).c.powers.push(p);
        }
        g.mons.get_mut(m).c.hp = 1;
        g.player.c.hp = 50;
        let (hp0, max0) = (g.player.c.hp, g.player.c.max_hp);
        let info = DamageInfo::new(Some(Creature::Player), 10, DamageType::Normal);
        let mut a = Action::Feed(FeedAction::new(Some(Creature::Monster(m)), info, 3));
        a.update(&mut g);
        assert!(g.mons.get(m).c.is_dying);
        (hp0, max0, g.player.c.hp, g.player.c.max_hp)
    }

    #[test]
    fn a_kill_raises_max_hp_unless_minion() {
        let (hp0, max0, hp, max) = kill_with_feed(false);
        assert_eq!((hp - hp0, max - max0), (3, 3));
        let (hp0, max0, hp, max) = kill_with_feed(true);
        assert_eq!((hp, max), (hp0, max0));
    }
}
