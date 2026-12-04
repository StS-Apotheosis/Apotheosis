//! Java: com/megacrit/cardcrawl/cards/blue/Blizzard.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;

/// `Blizzard`.
pub struct Blizzard;

/// The generated id the class registers under (`CardId::Blizzard`).
pub const ID: CardId = CardId::Blizzard;

// `new Blizzard()` (:21-37): the constructor's values come from the jar dump (`CardDef`).

/// The loops of `use` (:41-47) and `applyPowers` (:62-68): the Frosts in
/// `orbsChanneledThisCombat` (`crate::orbs::OrbCounts` keeps one count per class).
fn frost_count(g: &Game) -> i32 {
    g.am.orbs_channeled_this_combat.of(OrbId::Frost)
}

impl CardClass for Blizzard {
    /// Ported in full (the multi-character port's wave unit D-m20-25).
    const PORTED: bool = true;

    /// `use(p, m)` (:40-58).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let frost_count = frost_count(g);
        g.cards[c].base_damage = frost_count.wrapping_mul(g.cards[c].magic);
        // `this.calculateCardDamage(null)`: the virtual call, so this class's override.
        abstract_card::calculate_card_damage(g, c, None);
        // VFXAction(BlizzardEffect, 0.25F under FAST_MODE)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let a = DamageAllEnemiesAction::new(
            Some(Creature::Player),
            md,
            g.cards[c].damage_type_for_turn,
            false,
        );
        add_to_bottom(g, Action::DamageAllEnemies(a));
    }

    /// `applyPowers()` (:61-76).
    fn apply_powers(g: &mut Game, c: CardRef) {
        let frost_count = frost_count(g);
        if frost_count > 0 {
            g.cards[c].base_damage = frost_count.wrapping_mul(g.cards[c].magic);
            abstract_card::apply_powers_base(g, c);
            // rawDescription, initializeDescription: text
        }
    }

    /// `onMoveToDiscard()` (:79-82).
    fn on_move_to_discard(_g: &mut Game, _c: CardRef) {
        // rawDescription, initializeDescription: text
    }

    /// `calculateCardDamage(mo)` (:85-90).
    fn calculate_card_damage(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
        abstract_card::calculate_card_damage_base(g, c, mo);
        // rawDescription, initializeDescription: text
    }

    /// `upgrade()` (:93-98).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:101-103): the constructor (`new`)
}
