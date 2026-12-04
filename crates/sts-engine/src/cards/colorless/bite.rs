//! Java: com/megacrit/cardcrawl/cards/colorless/Bite.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::heal_action::HealAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Bite`.
pub struct Bite;

/// The generated id the class registers under (`CardId::Bite`).
pub const ID: CardId = CardId::Bite;

// `new Bite()` (:20-36): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Bite {
    /// Ported in full (M3 track X): everything it creates (VFXAction, DamageAction, HealAction) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:39-50): with a target, a `VFXAction(BiteEffect, 0.1F)` (FAST_MODE) that
    /// occupies a queue slot; then the hit and the heal.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        // AttackEffect.NONE
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::Heal(HealAction::new(p, p, magic)));
    }

    /// `upgrade()` (:53-59).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 1);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:62-64): the constructor (`new`)
}
