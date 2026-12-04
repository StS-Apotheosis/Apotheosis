//! Java: com/megacrit/cardcrawl/actions/common/AttackDamageRandomEnemyAction.java
//! [CALLS(single)]
//!
//! Unlike most actions it keeps its own `effect` field and branches on it (LIGHTNING queues an
//! SFX and a VFX placeholder too), so the effect is logic here: [`AttackEffect`].

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::sfx_action::SfxAction;
use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{CardRef, abstract_card};
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::monster_group;

/// `AbstractGameAction.AttackEffect` (J:actions/AbstractGameAction.java:99-112). Elsewhere it
/// only picks an animation; this action reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackEffect {
    BluntLight,
    BluntHeavy,
    SlashDiagonal,
    Smash,
    SlashHeavy,
    SlashHorizontal,
    SlashVertical,
    None,
    Fire,
    Poison,
    Shield,
    Lightning,
}

impl AttackEffect {
    pub const fn java_name(self) -> &'static str {
        match self {
            AttackEffect::BluntLight => "BLUNT_LIGHT",
            AttackEffect::BluntHeavy => "BLUNT_HEAVY",
            AttackEffect::SlashDiagonal => "SLASH_DIAGONAL",
            AttackEffect::Smash => "SMASH",
            AttackEffect::SlashHeavy => "SLASH_HEAVY",
            AttackEffect::SlashHorizontal => "SLASH_HORIZONTAL",
            AttackEffect::SlashVertical => "SLASH_VERTICAL",
            AttackEffect::None => "NONE",
            AttackEffect::Fire => "FIRE",
            AttackEffect::Poison => "POISON",
            AttackEffect::Shield => "SHIELD",
            AttackEffect::Lightning => "LIGHTNING",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttackDamageRandomEnemyAction {
    pub base: ActionBase,
    pub card: CardRef,
    pub effect: AttackEffect,
}

impl AttackDamageRandomEnemyAction {
    /// `new AttackDamageRandomEnemyAction(card, effect)` (:16-19); the one-argument form
    /// (:21-23) passes NONE. No base field is set (`actionType` stays null, duration 0).
    pub fn new(card: CardRef, effect: AttackEffect) -> Self {
        AttackDamageRandomEnemyAction {
            base: ActionBase::default(),
            card,
            effect,
        }
    }
}

impl ActionClass for AttackDamageRandomEnemyAction {
    const CLASS: &'static str = "actions.common.AttackDamageRandomEnemyAction";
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

    /// `update()` (:25-44): `getRandomMonster(null, true, cardRandomRng)`.
    fn update(&mut self, g: &mut Game) {
        self.base.target =
            monster_group::get_random_monster_card_random(g, None, true).map(Creature::Monster);
        if let Some(Creature::Monster(m)) = self.base.target {
            abstract_card::calculate_card_damage(g, self.card, Some(m));
            let card = &g.cards[self.card];
            let info = DamageInfo::new(
                Some(Creature::Player),
                card.damage,
                card.damage_type_for_turn,
            );
            // Not Java (game::Tally, the preview's counters): a hit at a random monster.
            g.tally.random_hits += 1;
            g.tally.random_hit_dmg = info.output;
            let target = self.base.target;
            if self.effect == AttackEffect::Lightning {
                let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
                add_to_top(g, Action::Damage(a));
                add_to_top(g, Action::Sfx(SfxAction::new()));
                // VFXAction(LightningEffect)
                add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
            } else {
                let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
                add_to_top(g, Action::Damage(a));
            }
        }
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.card(self.card), Value::str(self.effect.java_name())]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.card);
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/AttackDamageRandomEnemyAction.java:25-44): the LIGHTNING
    //! branch (no Ironclad card passes it) queues the hit, an SFX and a VFX placeholder, each to
    //! the top; any other effect queues the hit alone.

    use super::*;
    use crate::cards::abstract_card::make_copy;
    use crate::generated::ids::{CardId, EncounterId};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn lightning_queues_vfx_sfx_then_the_hit() {
        for (effect, want) in [
            (
                AttackEffect::Lightning,
                &["VFXAction", "SFXAction", "DamageAction"][..],
            ),
            (AttackEffect::SlashHorizontal, &["DamageAction"][..]),
        ] {
            let mut g = start_combat(
                &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
                TraceOpts::NONE,
            )
            .unwrap();
            g.am.actions.clear();
            let tmpl = make_copy(CardId::SwordBoomerang, &mut g.ids);
            let c = g.cards.push(tmpl);
            let mut a =
                Action::AttackDamageRandomEnemy(AttackDamageRandomEnemyAction::new(c, effect));
            a.update(&mut g);
            assert!(a.is_done());
            let q: Vec<&str> =
                g.am.actions
                    .iter()
                    .map(|a| a.class().rsplit('.').next().unwrap())
                    .collect();
            assert_eq!(q, want, "{effect:?}");
            let m = Creature::Monster(g.mons.list[0].r);
            assert_eq!(a.base().unwrap().target, Some(m));
        }
    }
}
