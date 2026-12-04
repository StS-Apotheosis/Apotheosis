//! Java: com/megacrit/cardcrawl/cards/green/GrandFinale.java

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

/// `GrandFinale`.
pub struct GrandFinale;

/// The generated id the class registers under (`CardId::GrandFinale`).
pub const ID: CardId = CardId::GrandFinale;

// `new GrandFinale()` (:19-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for GrandFinale {
    /// Everything it creates (DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-44).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :37-41: the VFXAction (its duration depends on FAST_MODE; cosmetic either way)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :43: `multiDamage` is what `useCard`'s `calculateCardDamage(null)` just computed
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let ty = g.cards[c].damage_type_for_turn;
        let a = DamageAllEnemiesAction::new(Some(Creature::Player), md, ty, false);
        add_to_bottom(g, Action::DamageAllEnemies(a));
    }

    /// `canUse(p, m)` (:55-65).
    fn can_use(g: &Game, c: CardRef, m: Option<MonRef>) -> bool {
        let can_use = abstract_card::can_use_base(g, c, m);
        if !can_use {
            return false;
        }
        // :59: `cantUseMessage` is text
        if !g.player.draw.is_empty() {
            return false;
        }
        can_use
    }

    /// `upgrade()` (:68-73).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 10);
        }
    }

    // Overrides with no logic to port:
    //   triggerOnGlowCheck (:47-52): card glow (rendering)
    //   makeCopy (:76-78): the constructor (`new`)
}
