//! Java: com/megacrit/cardcrawl/actions/common/HealAction.java   [CALLS(first)]
//!
//! `clearPostCombatActions` keeps a queued `HealAction` (`instanceof HealAction`,
//! J:actions/GameActionManager.java:123; `Action::survives_post_combat_clear`).

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::monsters::abstract_monster;

#[derive(Clone, Debug, PartialEq)]
pub struct HealAction {
    pub base: ActionBase,
}

impl HealAction {
    /// `new HealAction(target, source, amount)` (:8-16): `setValues` (duration 0.5), then
    /// `startDuration = duration`, then under FAST_MODE both become `ACTION_DUR_FAST`.
    pub fn new(target: Option<Creature>, source: Option<Creature>, amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(target, source, amount);
        base.start_duration = base.duration;
        // FAST_MODE
        base.duration = ACTION_DUR_FAST;
        base.start_duration = ACTION_DUR_FAST;
        base.action_type = Some(ActionType::Heal);
        HealAction { base }
    }

    /// `new HealAction(target, source, amount, duration)` (:18-21).
    pub fn with_duration(
        target: Option<Creature>,
        source: Option<Creature>,
        amount: i32,
        duration: f32,
    ) -> Self {
        let mut a = Self::new(target, source, amount);
        a.base.duration = duration;
        a.base.start_duration = duration;
        a
    }
}

impl ActionClass for HealAction {
    const CLASS: &'static str = "actions.common.HealAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:23-30): `target.heal(amount)`, the one-argument overload (the player's and
    /// the monster's overrides).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == self.base.start_duration {
            match self
                .base
                .target
                .expect("HealAction dereferences its target")
            {
                Creature::Player => abstract_player::heal(g, self.base.amount),
                Creature::Monster(m) => abstract_monster::heal(g, m, self.base.amount),
            }
        }
        self.base.tick_duration();
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/HealAction.java; J:actions/GameActionManager.java:118-130):
    //! the durations of both constructors, a monster target (`AbstractMonster.heal`, no relic
    //! hooks; no ported card heals a monster), and the post-combat clear keeping it.

    use super::*;
    use crate::actions::Action;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn durations_of_both_constructors() {
        let a = HealAction::new(Some(Creature::Player), None, 2);
        assert_eq!(a.base.duration.to_bits(), ACTION_DUR_FAST.to_bits());
        assert_eq!(a.base.start_duration.to_bits(), ACTION_DUR_FAST.to_bits());
        assert_eq!(a.base.action_type, Some(ActionType::Heal));
        let a = HealAction::with_duration(Some(Creature::Player), None, 2, 0.0);
        assert_eq!((a.base.duration, a.base.start_duration), (0.0, 0.0));
    }

    #[test]
    fn heals_a_monster_once_and_survives_the_post_combat_clear() {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        let m = g.mons.list[0].r;
        let max = g.mons.get(m).c.max_hp;
        g.mons.get_mut(m).c.hp = max - 5;
        let mut a = Action::Heal(HealAction::new(Some(Creature::Monster(m)), None, 3));
        assert!(a.survives_post_combat_clear());
        a.update(&mut g);
        assert_eq!(g.mons.get(m).c.hp, max - 2);
        while !a.is_done() {
            a.update(&mut g);
        }
        assert_eq!(g.mons.get(m).c.hp, max - 2, "only the first call heals");
        // Capped at maxHealth.
        let mut a = Action::Heal(HealAction::new(Some(Creature::Monster(m)), None, 9));
        a.update(&mut g);
        assert_eq!(g.mons.get(m).c.hp, max);
    }
}
