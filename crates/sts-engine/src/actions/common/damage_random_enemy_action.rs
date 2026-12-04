//! Java: com/megacrit/cardcrawl/actions/common/DamageRandomEnemyAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::monster_group;

#[derive(Clone, Debug, PartialEq)]
pub struct DamageRandomEnemyAction {
    pub base: ActionBase,
    /// The caller's `DamageInfo` object; the `DamageAction` it queues gets the same object
    /// (this action is done by then, so a copy is indistinguishable).
    pub info: DamageInfo,
}

impl DamageRandomEnemyAction {
    /// `new DamageRandomEnemyAction(info, effect)` (:10-14): no `setValues` (`target`, `source`
    /// null, `amount` and `duration` 0). `attackEffect` is cosmetic.
    pub fn new(info: DamageInfo) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::Damage),
            ..ActionBase::default()
        };
        DamageRandomEnemyAction { base, info }
    }
}

impl ActionClass for DamageRandomEnemyAction {
    const CLASS: &'static str = "actions.common.DamageRandomEnemyAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("info", FieldType::DamageInfo)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:16-24): `getRandomMonster(null, true, cardRandomRng)`, the hit to the top.
    fn update(&mut self, g: &mut Game) {
        self.base.target =
            monster_group::get_random_monster_card_random(g, None, true).map(Creature::Monster);
        if self.base.target.is_some() {
            // Not Java (game::Tally, the preview's counters): a hit at a random monster.
            g.tally.random_hits += 1;
            g.tally.random_hit_dmg = self.info.output;
            let a = DamageAction::new(g, self.base.target, DamageInfoRef::Owned(self.info));
            add_to_top(g, Action::Damage(a));
        }
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info)]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/DamageRandomEnemyAction.java:16-24): the hit goes to the top
    //! with the action's own info, and with every monster basically dead `getRandomMonster`
    //! returns null (J:monsters/MonsterGroup.java:161-164) and nothing is queued.

    use super::*;
    use crate::generated::enums::DamageType;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn run(kill_all: bool) -> (Game, Action) {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        if kill_all {
            for m in &mut g.mons.list {
                m.c.is_dying = true;
            }
        }
        let info = DamageInfo::new(Some(Creature::Player), 5, DamageType::Thorns);
        let mut a = Action::DamageRandomEnemy(DamageRandomEnemyAction::new(info));
        a.update(&mut g);
        assert!(a.is_done(), "one call");
        (g, a)
    }

    #[test]
    fn queues_the_hit_on_top_with_its_info() {
        let (g, a) = run(false);
        let m = Creature::Monster(g.mons.list[0].r);
        assert_eq!(a.base().unwrap().target, Some(m));
        let [Action::Damage(d)] = g.am.actions.iter().collect::<Vec<_>>()[..] else {
            panic!("want one DamageAction, got {:?}", g.am.actions);
        };
        assert_eq!(d.base.target, Some(m));
        assert_eq!(d.base.amount, 5);
        let info = d.info.get(&g);
        assert_eq!(info.ty, DamageType::Thorns);
        assert_eq!(info.owner, Some(Creature::Player));
    }

    #[test]
    fn no_live_monster_queues_nothing() {
        let (g, a) = run(true);
        assert_eq!(a.base().unwrap().target, None);
        assert!(g.am.actions.is_empty());
    }
}
