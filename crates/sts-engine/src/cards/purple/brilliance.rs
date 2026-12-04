//! Java: com/megacrit/cardcrawl/cards/purple/Brilliance.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Brilliance`.
pub struct Brilliance;

/// The generated id the class registers under (`CardId::Brilliance`).
pub const ID: CardId = CardId::Brilliance;

// `new Brilliance()` (:17-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Brilliance {
    /// Everything it creates (DamageAction) is ported.
    const PORTED: bool = true;

    /// `applyPowers()` (:35-42): `baseMagicNumber` becomes the combat's gained Mantra
    /// (`GameActionManager.mantraGained`, `g.am.mantra_gained`) and is added to `baseDamage`
    /// for the base computation (a Java int sum). `magicNumber` is not written here.
    fn apply_powers(g: &mut Game, c: CardRef) {
        let real_base_damage = g.cards[c].base_damage;
        g.cards[c].base_magic = g.am.mantra_gained;
        g.cards[c].base_damage = g.cards[c].base_damage.wrapping_add(g.cards[c].base_magic);
        abstract_card::apply_powers_base(g, c);
        let card = &mut g.cards[c];
        card.base_damage = real_base_damage;
        card.is_damage_modified = card.damage != card.base_damage;
    }

    /// `calculateCardDamage(mo)` (:45-52).
    fn calculate_card_damage(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
        g.cards[c].base_magic = g.am.mantra_gained;
        let real_base_damage = g.cards[c].base_damage;
        g.cards[c].base_damage = g.cards[c].base_damage.wrapping_add(g.cards[c].base_magic);
        abstract_card::calculate_card_damage_base(g, c, mo);
        let card = &mut g.cards[c];
        card.base_damage = real_base_damage;
        card.is_damage_modified = card.damage != card.base_damage;
    }

    /// `use(p, m)` (:55-59): `damage += magicNumber` (:56), which the next statement's
    /// `calculateCardDamage(m)` (:57, this class's override) overwrites whenever it computes a
    /// damage; then the hit with the card's `damage`. The four-argument DamageAction's FIRE is
    /// display and its `superFast` is `skipWait` (no wait is queued under FAST_MODE either
    /// way).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        g.cards[c].damage = g.cards[c].damage.wrapping_add(g.cards[c].magic);
        Self::calculate_card_damage(g, c, m);
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:62-67).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:70-72): the constructor (`new`)
}
