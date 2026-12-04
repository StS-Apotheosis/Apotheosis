//! Java: com/megacrit/cardcrawl/actions/common/InstantKillAction.java   [CALLS(single)]
//!
//! No class of the game queues it in Acts 1-3 (the census's reachable list leaves it out); the
//! engine's one user is the test-only `auto_win` input of a `survival` episode
//! (protocol.md §7.2; notes/design.md "M5 verification route"), which queues one per living
//! monster at the bottom.

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::monsters;

#[derive(Clone, Debug, PartialEq)]
pub struct InstantKillAction {
    pub base: ActionBase,
}

impl InstantKillAction {
    /// `new InstantKillAction(target)` (:9-12): `source = null`, `target = target`; `setValues` is
    /// never called, so the base keeps its initialisers (duration 0, amount 0, `actionType`
    /// null).
    pub fn new(target: Creature) -> Self {
        InstantKillAction {
            base: ActionBase {
                source: None,
                target: Some(target),
                ..ActionBase::default()
            },
        }
    }
}

impl ActionClass for InstantKillAction {
    const CLASS: &'static str = "actions.common.InstantKillAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:14-20): the target's `currentHealth` to 0 (`healthBarUpdatedEvent()` is
    /// cosmetic), then `target.damage(new DamageInfo(null, 0, HP_LOSS))`, the creature's own
    /// `damage` (a monster class's override first: J:monsters/AbstractMonster.java:614-710 runs
    /// the hooks with 0 damage, then `currentHealth <= 0` → `die()` and, when the group is
    /// basically dead, `cleanCardQueue` and the hidden combat panels; nothing at all for a monster
    /// already dying or escaping, whose health stays 0). Done in the one call.
    fn update(&mut self, g: &mut Game) {
        let t = self
            .base
            .target
            .expect("InstantKillAction dereferences its target");
        g.core_mut(t).hp = 0;
        let mut info = DamageInfo::new(None, 0, DamageType::HpLoss);
        match t {
            Creature::Player => abstract_player::damage(g, &mut info),
            Creature::Monster(m) => monsters::damage(g, m, &mut info),
        }
        self.base.is_done = true;
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/InstantKillAction.java;
    //! J:monsters/AbstractMonster.java:614-710; J:monsters/exordium/AcidSlime_L.java `damage`):
    //! the constructor's base fields, one call, a kill through the normal death path (the
    //! block lost at death, a split-at-half monster dies whole), and the fight's end.

    use super::*;
    use crate::actions::Action;
    use crate::actions::game_action_manager::add_to_bottom;
    use crate::game::Outcome;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn the_constructor_sets_only_target() {
        let a = InstantKillAction::new(Creature::Player);
        assert_eq!(a.base.target, Some(Creature::Player));
        assert_eq!(a.base.source, None);
        assert_eq!(a.base.action_type, None);
        assert_eq!((a.base.duration, a.base.amount), (0.0, 0));
        assert!(!a.base.is_done);
        // `actionType` null: not a DAMAGE action, so `clearPostCombatActions` drops it.
        assert!(!Action::InstantKill(a).survives_post_combat_clear());
    }

    #[test]
    fn kills_a_blocking_monster_in_one_call() {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::JawWorm),
            TraceOpts::NONE,
        )
        .unwrap();
        crate::settle::run_until_decision(&mut g);
        let m = g.mons.list[0].r;
        g.mons.get_mut(m).c.block = 12;
        let mut a = Action::InstantKill(InstantKillAction::new(Creature::Monster(m)));
        a.update(&mut g);
        assert!(a.is_done(), "done in the first call");
        let c = &g.mons.get(m).c;
        assert_eq!(c.hp, 0);
        assert!(c.is_dying, "die() ran");
        // HP_LOSS skips `decrementBlock` (J:core/AbstractCreature.java:179-180); the death path
        // then drops the block (`loseBlock()`, J:monsters/AbstractMonster.java:709-713).
        assert_eq!(c.block, 0);
    }

    #[test]
    fn a_split_at_half_monster_dies_whole_and_the_fight_ends() {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(5, EncounterId::LargeSlime),
            TraceOpts::NONE,
        )
        .unwrap();
        crate::settle::run_until_decision(&mut g);
        let n = g.mons.list.len();
        let targets: Vec<_> = g.mons.list.iter().map(|e| e.r).collect();
        for m in targets {
            add_to_bottom(
                &mut g,
                Action::InstantKill(InstantKillAction::new(Creature::Monster(m))),
            );
        }
        crate::settle::run_until_decision(&mut g);
        assert_eq!(g.mons.list.len(), n, "no split spawned");
        assert!(g.mons.list.iter().all(|e| g.mons.get(e.r).c.is_dying));
        assert_eq!(g.outcome, Some(Outcome::CombatWon));
    }
}
