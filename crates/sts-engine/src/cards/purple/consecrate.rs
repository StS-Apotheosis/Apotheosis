//! Java: com/megacrit/cardcrawl/cards/purple/Consecrate.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Consecrate`.
pub struct Consecrate;

/// The generated id the class registers under (`CardId::Consecrate`).
pub const ID: CardId = CardId::Consecrate;

// `new Consecrate()` (:18-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Consecrate {
    /// Everything it creates (SFXAction, VFXAction, DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-39).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // VFXAction(p, CleaveEffect, 0.1F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let dt = g.cards[c].damage_type_for_turn;
        let a = DamageAllEnemiesAction::new(Some(Creature::Player), md, dt, false);
        add_to_bottom(g, Action::DamageAllEnemies(a));
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
