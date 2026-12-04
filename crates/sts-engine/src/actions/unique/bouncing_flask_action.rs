//! Java: com/megacrit/cardcrawl/actions/unique/BouncingFlaskAction.java   [CALLS(single)]

use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{self, add_to_top};
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::monster_group;
use crate::powers::poison_power;

/// `DURATION` (:14): the constructor's 0.01F.
const DURATION: f32 = 0.01;

/// `BouncingFlaskAction` (a leaf action: `Action::BouncingFlask`).
#[derive(Clone, Debug, PartialEq)]
pub struct BouncingFlaskAction {
    pub base: ActionBase,
    /// `int numTimes` (:16).
    pub num_times: i32,
    /// `int amount` (:17).
    pub amount: i32,
}

impl BouncingFlaskAction {
    /// `new BouncingFlaskAction(target, amount, numTimes)` (:19-25): `setValues` is not called,
    /// so `source` stays null and the base `amount` 0 (the field `amount` shadows it).
    pub fn new(target: Option<Creature>, amount: i32, num_times: i32) -> Self {
        let base = ActionBase {
            target,
            action_type: Some(ActionType::Debuff),
            duration: DURATION,
            ..ActionBase::default()
        };
        BouncingFlaskAction {
            base,
            num_times,
            amount,
        }
    }
}

impl LeafActionClass for BouncingFlaskAction {
    /// Ported in full.
    const PORTED: bool = true;
}

impl ActionClass for BouncingFlaskAction {
    const CLASS: &'static str = "actions.unique.BouncingFlaskAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 121 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("numTimes", FieldType::Int),
        FieldDecl::new("amount", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:28-58).
    fn update(&mut self, g: &mut Game) {
        // :29-30
        let Some(target) = self.base.target else {
            self.base.is_done = true;
            return;
        };
        // :31-33
        if monster_group::are_monsters_basically_dead(g) {
            game_action_manager::clear_post_combat_actions(g);
            self.base.is_done = true;
            return;
        }
        // :35
        if self.num_times > 1 && !monster_group::are_monsters_basically_dead(g) {
            self.num_times -= 1;
            // :37, `getRandomMonster(null, true, cardRandomRng)`: Java dereferences the result
            // (a null one would be an NPE).
            let random_monster = monster_group::get_random_monster_card_random(g, None, true)
                .expect("BouncingFlaskAction dereferences the random monster");
            // :38
            let a = BouncingFlaskAction::new(
                Some(Creature::Monster(random_monster)),
                self.amount,
                self.num_times,
            );
            add_to_top(g, Action::BouncingFlask(a));
            // :39, `VFXAction(PotionBounceEffect, 0.4F)`: a queue slot, no logic.
            add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        // :42
        if g.core(target).hp > 0 {
            // :43-52, `new ApplyPowerAction(target, player, new PoisonPower(..), amount, true,
            // POISON)`: isFast only matters outside FAST_MODE, which is pinned on.
            let pw = poison_power::new(target, Creature::Player, self.amount);
            let a = ApplyPowerAction::new(g, Some(target), Some(Creature::Player), pw, self.amount);
            add_to_top(g, Action::ApplyPower(a));
            // :53, `new WaitAction(0.1F)`
            add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
        }
        // :56
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Int(self.num_times as i64),
            Value::Int(self.amount as i64),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/BouncingFlaskAction.java:29-33): the branches lockstep cannot
    //! reach (a bounce that finds every monster dying is cleared by the kill before it runs).

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultists3),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        g
    }

    #[test]
    fn a_null_target_or_a_dead_room_ends_it_without_queueing() {
        let mut g = game();
        let mut a = BouncingFlaskAction::new(None, 3, 3);
        a.update(&mut g);
        assert!(a.base.is_done && g.am.actions.is_empty());

        let m = g.mons.list[0].r;
        for k in 0..g.mons.list.len() {
            g.mons.list[k].c.is_dying = true;
        }
        let counter = g.rng.card_random.counter;
        let mut a = BouncingFlaskAction::new(Some(Creature::Monster(m)), 3, 3);
        a.update(&mut g);
        assert!(a.base.is_done && g.am.actions.is_empty());
        assert_eq!(g.rng.card_random.counter, counter, "no draw");
    }

    /// The last throw (`numTimes` 1) draws nothing and queues the poison, with the wait above it.
    #[test]
    fn the_last_throw_draws_no_target() {
        let mut g = game();
        let m = g.mons.list[0].r;
        let counter = g.rng.card_random.counter;
        let mut a = BouncingFlaskAction::new(Some(Creature::Monster(m)), 3, 1);
        a.update(&mut g);
        assert_eq!(g.rng.card_random.counter, counter);
        let q: Vec<_> =
            g.am.actions
                .iter()
                .map(|a| a.class().rsplit('.').next().unwrap())
                .collect();
        assert_eq!(q, ["WaitAction", "ApplyPowerAction"]);
    }
}
