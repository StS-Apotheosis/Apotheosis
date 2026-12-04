//! Java: com/megacrit/cardcrawl/cards/red/Hemokinesis.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Hemokinesis`.
pub struct Hemokinesis;

/// The generated id the class registers under (`CardId::Hemokinesis`).
pub const ID: CardId = CardId::Hemokinesis;

// `new Hemokinesis()` (:19-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Hemokinesis {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:37-44): the HP loss is queued before the hit.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // VFXAction(HemokinesisEffect, 0.5F)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        let p = Some(Creature::Player);
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        add_to_bottom(g, Action::LoseHP(LoseHPAction::new(p, p, magic)));
        let info = DamageInfo::new(p, damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 5);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
