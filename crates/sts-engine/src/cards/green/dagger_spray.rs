//! Java: com/megacrit/cardcrawl/cards/green/DaggerSpray.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `DaggerSpray`.
pub struct DaggerSpray;

/// The generated id the class registers under (`CardId::DaggerSpray`).
pub const ID: CardId = CardId::DaggerSpray;

// `new DaggerSpray()` (:18-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DaggerSpray {
    /// Everything it creates (DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-40).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :36 VFXAction(DaggerSprayEffect, 0.0F): a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :37, `multiDamage` is what `useCard`'s `calculateCardDamage(null)` just computed
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let ty = g.cards[c].damage_type_for_turn;
        let a = DamageAllEnemiesAction::new(Some(Creature::Player), md, ty, false);
        add_to_bottom(g, Action::DamageAllEnemies(a));
        // :38
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :39: `multiDamage` again, a fresh copy
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let ty = g.cards[c].damage_type_for_turn;
        let a = DamageAllEnemiesAction::new(Some(Creature::Player), md, ty, false);
        add_to_bottom(g, Action::DamageAllEnemies(a));
    }

    /// `upgrade()` (:43-48).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:51-53): the constructor (`new`)
}
