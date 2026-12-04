//! Java: com/megacrit/cardcrawl/actions/defect/NewRipAndTearAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::attack_damage_random_enemy_action::{
    AttackDamageRandomEnemyAction, AttackEffect,
};
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::game::Game;

/// `NewRipAndTearAction` (a leaf action: `Action::NewRipAndTear`).
#[derive(Clone, Debug, PartialEq)]
pub struct NewRipAndTearAction {
    pub base: ActionBase,
    /// `AbstractCard card` of `AttackDamageRandomEnemyAction` (J:actions/common/AttackDamageRandomEnemyAction.java:13).
    pub card: Option<CardRef>,
    /// `AbstractGameAction.AttackEffect effect` of `AttackDamageRandomEnemyAction` (J:actions/common/AttackDamageRandomEnemyAction.java:14).
    pub effect: AttackEffect,
}

impl NewRipAndTearAction {
    /// `new NewRipAndTearAction(card)` (:12-14).
    pub fn new(card: CardRef) -> Self {
        // :13, `super(card)`: AttackDamageRandomEnemyAction's one-argument constructor passes
        // NONE (J:actions/common/AttackDamageRandomEnemyAction.java:21-23); no base field is set.
        NewRipAndTearAction {
            base: ActionBase::default(),
            card: Some(card),
            effect: AttackEffect::None,
        }
    }
}

impl LeafActionClass for NewRipAndTearAction {
    /// Ported in full.
    const PORTED: bool = true;
}

impl ActionClass for NewRipAndTearAction {
    const CLASS: &'static str = "actions.defect.NewRipAndTearAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 88 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("card", FieldType::Card),
        FieldDecl::new("effect", FieldType::Enum),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-32).
    fn update(&mut self, g: &mut Game) {
        // :18-20, `if (!Settings.FAST_MODE) addToTop(new WaitAction(0.1F))`: FAST_MODE is
        // pinned on.
        // :22, `super.update()`: AttackDamageRandomEnemyAction's body on this action's base and
        // fields (it sets `target` and `isDone`).
        let card = self
            .card
            .expect("AttackDamageRandomEnemyAction dereferences its card");
        let mut sup = AttackDamageRandomEnemyAction::new(card, self.effect);
        sup.base = self.base;
        sup.update(g);
        self.base = sup.base;
        // :23-27, FAST_MODE: `addToTop(new WaitAction(0.05F))`.
        add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
        // :29-31
        if self.base.target.is_some() {
            // VFXAction(RipAndTearEffect)
            add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.card_opt(self.card), Value::str(self.effect.java_name())]
    }

    /// The card objects the action holds, in `FIELDS` order.
    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(c) = self.card {
            v(c);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/defect/NewRipAndTearAction.java:17-32): with FAST_MODE on, the
    //! superclass's hit goes to the top, then a WaitAction above it, then the VFX above that when
    //! a target was drawn; with no living monster (`getRandomMonster` returns null, which lockstep
    //! does not reach: a kill clears the queue's later copies) the Wait alone.

    use super::*;
    use crate::cards::abstract_card::make_copy;
    use crate::creature::Creature;
    use crate::generated::ids::{CardId, EncounterId};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn run(dying: bool) -> (Vec<&'static str>, Option<Creature>) {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        if dying {
            for m in g.mons.list.iter_mut() {
                m.c.is_dying = true;
            }
        }
        let tmpl = make_copy(CardId::RipAndTear, &mut g.ids);
        let c = g.cards.push(tmpl);
        let mut a = Action::NewRipAndTear(NewRipAndTearAction::new(c));
        a.update(&mut g);
        assert!(a.is_done());
        let q =
            g.am.actions
                .iter()
                .map(|a| a.class().rsplit('.').next().unwrap())
                .collect();
        (q, a.base().unwrap().target)
    }

    #[test]
    fn queues_vfx_wait_then_the_hit_and_the_wait_alone_without_a_target() {
        let m = run(false).1;
        assert_eq!(
            run(false),
            (vec!["VFXAction", "WaitAction", "DamageAction"], m)
        );
        assert!(m.is_some());
        assert_eq!(run(true), (vec!["WaitAction"], None));
    }
}
