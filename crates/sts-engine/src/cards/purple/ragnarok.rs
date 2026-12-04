//! Java: com/megacrit/cardcrawl/cards/purple/Ragnarok.java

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

/// `Ragnarok`.
pub struct Ragnarok;

/// The generated id the class registers under (`CardId::Ragnarok`).
pub const ID: CardId = CardId::Ragnarok;

// `new Ragnarok()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Ragnarok {
    /// Everything it creates (AttackDamageRandomEnemyAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-37).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let mut i = 0;
        while i < magic {
            let a = AttackDamageRandomEnemyAction::new(c, AttackEffect::Lightning);
            add_to_bottom(g, Action::AttackDamageRandomEnemy(a));
            i += 1;
        }
    }

    /// `upgrade()` (:40-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 1);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
