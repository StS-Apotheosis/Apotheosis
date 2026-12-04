//! Java: com/megacrit/cardcrawl/cards/red/SeverSoul.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::exhaust_all_non_attack_action::ExhaustAllNonAttackAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SeverSoul`.
pub struct SeverSoul;

/// The generated id the class registers under (`CardId::SeverSoul`).
pub const ID: CardId = CardId::SeverSoul;

// `new SeverSoul()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SeverSoul {
    /// Ported in full (M2 T1b).
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        add_to_bottom(
            g,
            Action::ExhaustAllNonAttack(ExhaustAllNonAttackAction::new()),
        );
        let (damage, dt) = {
            let card = &g.cards[c];
            (card.damage, card.damage_type_for_turn)
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let target = m.map(Creature::Monster);
        let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:44-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 6);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:39-41): the constructor (`new`)
}
