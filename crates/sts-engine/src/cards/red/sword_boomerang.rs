//! Java: com/megacrit/cardcrawl/cards/red/SwordBoomerang.java

use crate::actions::Action;
use crate::actions::common::attack_damage_random_enemy_action::{
    AttackDamageRandomEnemyAction, AttackEffect,
};
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SwordBoomerang`.
pub struct SwordBoomerang;

/// The generated id the class registers under (`CardId::SwordBoomerang`).
pub const ID: CardId = CardId::SwordBoomerang;

// `new SwordBoomerang()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SwordBoomerang {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:33-37): `magicNumber` random hits, each targeted (and its damage
    /// recalculated) when it runs.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let mut i = 0;
        while i < magic {
            let a = AttackDamageRandomEnemyAction::new(c, AttackEffect::SlashHorizontal);
            add_to_bottom(g, Action::AttackDamageRandomEnemy(a));
            i += 1;
        }
    }

    /// `upgrade()` (:40-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
