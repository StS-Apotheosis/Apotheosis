//! Java: com/megacrit/cardcrawl/actions/common/ApplyPowerToRandomEnemyAction.java   [CALLS(single)]

use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::attack_damage_random_enemy_action::AttackEffect;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::monster_group;
use crate::powers::{self, Power, PowerRef};

/// `ApplyPowerToRandomEnemyAction` (a leaf action: `Action::ApplyPowerToRandomEnemy`).
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyPowerToRandomEnemyAction {
    pub base: ActionBase,
    /// `AbstractPower powerToApply` (:9).
    pub power_to_apply: Option<PowerRef>,
    /// `boolean isFast` (:10).
    pub is_fast: bool,
    /// `AbstractGameAction.AttackEffect effect` (:11).
    pub effect: AttackEffect,
}

impl ApplyPowerToRandomEnemyAction {
    /// `new ApplyPowerToRandomEnemyAction(source, powerToApply, stackAmount, isFast, effect)` (:13-20).
    /// `setValues(null, source, stackAmount)` (duration 0.5, `actionType` stays null); the power
    /// object goes into the arena, which holds every power object of the combat.
    pub fn new(
        g: &mut Game,
        source: Option<Creature>,
        power_to_apply: Power,
        stack_amount: i32,
        is_fast: bool,
        effect: AttackEffect,
    ) -> Self {
        let mut base = ActionBase::default();
        base.set_values(None, source, stack_amount);
        let power_to_apply = Some(g.powers.alloc(power_to_apply));
        ApplyPowerToRandomEnemyAction {
            base,
            power_to_apply,
            is_fast,
            effect,
        }
    }

    /// `new ApplyPowerToRandomEnemyAction(source, powerToApply, stackAmount, isFast)` (:22-24).
    pub fn new_2(
        g: &mut Game,
        source: Option<Creature>,
        power_to_apply: Power,
        stack_amount: i32,
        is_fast: bool,
    ) -> Self {
        Self::new(
            g,
            source,
            power_to_apply,
            stack_amount,
            is_fast,
            AttackEffect::None,
        )
    }

    /// `new ApplyPowerToRandomEnemyAction(source, powerToApply, stackAmount)` (:26-28).
    pub fn new_3(
        g: &mut Game,
        source: Option<Creature>,
        power_to_apply: Power,
        stack_amount: i32,
    ) -> Self {
        Self::new_2(g, source, power_to_apply, stack_amount, false)
    }

    /// `new ApplyPowerToRandomEnemyAction(source, powerToApply)` (:30-32).
    pub fn new_4(g: &mut Game, source: Option<Creature>, power_to_apply: Power) -> Self {
        Self::new_3(g, source, power_to_apply, -1)
    }
}

impl LeafActionClass for ApplyPowerToRandomEnemyAction {
    /// Everything it creates (ApplyPowerAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for ApplyPowerToRandomEnemyAction {
    const CLASS: &'static str = "actions.common.ApplyPowerToRandomEnemyAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 24 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("powerToApply", FieldType::Power),
        FieldDecl::new("isFast", FieldType::Bool),
        FieldDecl::new("effect", FieldType::Enum),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:35-43): `getRandomMonster(null, true, cardRandomRng)`; the power's owner
    /// becomes the target, and with a target an `ApplyPowerAction(target, source, powerToApply,
    /// amount, isFast, effect)` goes to the top (FAST_MODE is pinned on, so `isFast` and the
    /// effect change nothing there: the four-argument constructor). With no target Java sets
    /// the owner to null on a power nothing applies; `owner` is not optional here, so it is left.
    fn update(&mut self, g: &mut Game) {
        self.base.target =
            monster_group::get_random_monster_card_random(g, None, true).map(Creature::Monster);
        let p = self
            .power_to_apply
            .expect("the constructors always set powerToApply");
        if let Some(target) = self.base.target {
            g.powers[p].owner = target;
            // Not Java: ApplyPowerAction takes its power by value and puts it in the arena; the
            // copy is that same object's state (the arena is append-only, the old slot unused).
            let power = g.powers[p].clone();
            let a =
                ApplyPowerAction::new(g, Some(target), self.base.source, power, self.base.amount);
            add_to_top(g, Action::ApplyPower(a));
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::opt(self.power_to_apply, |p| cx.power(p)),
            Value::Bool(self.is_fast),
            Value::str(self.effect.java_name()),
        ]
    }

    /// The power's card-valued fields (canonical traversal step 4: inside a `power` field).
    fn visit_cards(&self, g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(p) = self.power_to_apply {
            powers::visit_f_cards(&g.powers[p].data, v);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/ApplyPowerToRandomEnemyAction.java): the constructors'
    //! chain (:13-32; only the five-argument form has a caller, The Specimen's), and `update`
    //! (:35-43) with and without a target. Without one (every monster dying: a Specimen's action
    //! left in the queue is dropped by the kill's `clearPostCombatActions` before it runs, so
    //! lockstep cannot reach it) nothing is queued.

    use super::*;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::powers::poison_power;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        g
    }

    #[test]
    fn the_short_constructors_pass_minus_one_not_fast_and_none() {
        let mut g = game();
        let pw = poison_power::new(Creature::Player, Creature::Player, 4);
        let a = ApplyPowerToRandomEnemyAction::new_4(&mut g, Some(Creature::Player), pw);
        assert_eq!(a.base.amount, -1);
        assert_eq!(a.base.target, None);
        assert_eq!(a.base.source, Some(Creature::Player));
        assert_eq!(a.base.duration, 0.5);
        assert_eq!(a.base.action_type, None);
        assert!(!a.is_fast);
        assert_eq!(a.effect, AttackEffect::None);
        let p = a.power_to_apply.unwrap();
        assert_eq!((g.powers[p].id, g.powers[p].amount), (PowerId::Poison, 4));
    }

    #[test]
    fn a_target_gets_the_power_at_the_top_and_none_gets_nothing() {
        for dying in [false, true] {
            let mut g = game();
            let m = Creature::Monster(g.mons.list[0].r);
            g.core_mut(m).is_dying = dying;
            let pw = poison_power::new(Creature::Player, Creature::Player, 5);
            let a = ApplyPowerToRandomEnemyAction::new(
                &mut g,
                Some(Creature::Player),
                pw,
                5,
                false,
                AttackEffect::Poison,
            );
            let mut a = Action::ApplyPowerToRandomEnemy(a);
            a.update(&mut g);
            assert!(a.is_done());
            if dying {
                assert!(g.am.actions.is_empty());
                assert_eq!(a.base().unwrap().target, None);
                continue;
            }
            assert_eq!(a.base().unwrap().target, Some(m));
            assert_eq!(g.am.actions.len(), 1);
            let Action::ApplyPower(ap) = &g.am.actions[0] else {
                panic!("an ApplyPowerAction at the top")
            };
            assert_eq!(ap.base.target, Some(m));
            assert_eq!(ap.base.source, Some(Creature::Player));
            assert_eq!(ap.base.amount, 5);
            let q = ap.power_to_apply;
            assert_eq!((g.powers[q].id, g.powers[q].owner), (PowerId::Poison, m));
        }
    }
}
