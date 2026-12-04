//! Java: com/megacrit/cardcrawl/actions/defect/NewThunderStrikeAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::common::attack_damage_random_enemy_action::{
    AttackDamageRandomEnemyAction, AttackEffect,
};
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::sfx_action::SfxAction;
use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::game::Game;

/// `NewThunderStrikeAction` (a leaf action: `Action::NewThunderStrike`).
#[derive(Clone, Debug, PartialEq)]
pub struct NewThunderStrikeAction {
    pub base: ActionBase,
    /// `AbstractCard card` of `AttackDamageRandomEnemyAction` (J:actions/common/AttackDamageRandomEnemyAction.java:13).
    pub card: Option<CardRef>,
    /// `AbstractGameAction.AttackEffect effect` of `AttackDamageRandomEnemyAction` (J:actions/common/AttackDamageRandomEnemyAction.java:14).
    pub effect: AttackEffect,
}

impl NewThunderStrikeAction {
    /// `new NewThunderStrikeAction(card)` (:13-15).
    pub fn new(card: CardRef) -> Self {
        // :14, `super(card)`: AttackDamageRandomEnemyAction's one-argument constructor passes
        // NONE (J:actions/common/AttackDamageRandomEnemyAction.java:21-23); no base field is set.
        NewThunderStrikeAction {
            base: ActionBase::default(),
            card: Some(card),
            effect: AttackEffect::None,
        }
    }
}

impl LeafActionClass for NewThunderStrikeAction {
    /// Everything it creates (the superclass's DamageAction, the SFXAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for NewThunderStrikeAction {
    const CLASS: &'static str = "actions.defect.NewThunderStrikeAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 47 instances.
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

    /// `update()` (:18-29).
    fn update(&mut self, g: &mut Game) {
        // :19-21, `if (!Settings.FAST_MODE) addToTop(new WaitAction(0.1F))`: FAST_MODE is
        // pinned on.
        // :23, `super.update()`: AttackDamageRandomEnemyAction's body on this action's base and
        // fields (it sets `target` and `isDone`; with NONE the hit alone goes to the top).
        let card = self
            .card
            .expect("AttackDamageRandomEnemyAction dereferences its card");
        let mut sup = AttackDamageRandomEnemyAction::new(card, self.effect);
        sup.base = self.base;
        sup.update(g);
        self.base = sup.base;
        // :24-28
        if self.base.target.is_some() {
            // VFXAction(LightningEffect)
            add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
            // VFXAction(FlashAtkImgEffect)
            add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
            add_to_top(g, Action::Sfx(SfxAction::new()));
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
    //! Java-cited (J:actions/defect/NewThunderStrikeAction.java:18-29): with FAST_MODE on, the
    //! superclass's hit goes to the top, then the two VFX slots and the SFX above it when a
    //! target was drawn; with no living monster (`getRandomMonster` returns null, which lockstep
    //! does not reach: a kill clears the queue's later copies) nothing is queued.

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
        let tmpl = make_copy(CardId::ThunderStrike, &mut g.ids);
        let c = g.cards.push(tmpl);
        let mut a = Action::NewThunderStrike(NewThunderStrikeAction::new(c));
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
    fn queues_sfx_two_vfx_then_the_hit_and_nothing_without_a_target() {
        let (q, m) = run(false);
        assert_eq!(
            q,
            vec!["SFXAction", "VFXAction", "VFXAction", "DamageAction"]
        );
        assert!(matches!(m, Some(Creature::Monster(_))));
        assert_eq!(run(true), (vec![], None));
    }
}
