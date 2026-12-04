//! Java: com/megacrit/cardcrawl/cards/red/Pummel.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::pummel_damage_action::PummelDamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Pummel`.
pub struct Pummel;

/// The generated id the class registers under (`CardId::Pummel`).
pub const ID: CardId = CardId::Pummel;

// `new Pummel()` (:17-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Pummel {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:36-42): `magicNumber - 1` PummelDamageActions (`for i = 1; i < magic`),
    /// then one DamageAction, each with its own `DamageInfo`.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn, card.magic)
        };
        let p = Some(Creature::Player);
        let target = m.map(Creature::Monster);
        let mut i = 1;
        while i < magic {
            let a = PummelDamageAction::new(target, DamageInfo::new(p, damage, dt));
            add_to_bottom(g, Action::PummelDamage(a));
            i += 1;
        }
        let info = DamageInfo::new(p, damage, dt);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:45-52). The description change is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
