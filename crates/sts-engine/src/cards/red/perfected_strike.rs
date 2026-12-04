//! Java: com/megacrit/cardcrawl/cards/red/PerfectedStrike.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardTags;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `PerfectedStrike`.
pub struct PerfectedStrike;

/// The generated id the class registers under (`CardId::PerfectedStrike`).
pub const ID: CardId = CardId::PerfectedStrike;

// `new PerfectedStrike()` (:17-33): the constructor's values come from the jar dump (`CardDef`).

/// `countCards()` (:35-57): the STRIKE-tagged cards of the hand, the draw pile and the discard
/// pile (the exhaust pile and limbo do not count).
fn count_cards(g: &Game) -> i32 {
    let mut count = 0;
    for &c in &g.player.hand {
        if is_strike(&g.cards[c]) {
            count += 1;
        }
    }
    for &c in &g.player.draw {
        if is_strike(&g.cards[c]) {
            count += 1;
        }
    }
    for &c in &g.player.discard {
        if is_strike(&g.cards[c]) {
            count += 1;
        }
    }
    count
}

/// `isStrike(c)` (:59-61): `c.hasTag(STRIKE)`. Tags are set by the constructors and no in-scope
/// code changes them, so they are the jar dump's static ones.
fn is_strike(c: &Card) -> bool {
    c.def().base.has_tag(CardTags::Strike)
}

/// The shared prologue of both overrides (:70-71, :79-80): `baseDamage` raised by
/// `magicNumber * countCards()` (Java int arithmetic); returns the real one.
fn raise_base_damage(g: &mut Game, c: CardRef) -> i32 {
    let real_base_damage = g.cards[c].base_damage;
    let bonus = g.cards[c].magic.wrapping_mul(count_cards(g));
    g.cards[c].base_damage = real_base_damage.wrapping_add(bonus);
    real_base_damage
}

/// The shared epilogue (:73-74, :82-83).
fn restore_base_damage(g: &mut Game, c: CardRef, real_base_damage: i32) {
    let card = &mut g.cards[c];
    card.base_damage = real_base_damage;
    card.is_damage_modified = card.damage != card.base_damage;
}

impl CardClass for PerfectedStrike {
    /// Everything it creates (DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:64-66).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `calculateCardDamage(mo)` (:69-75).
    fn calculate_card_damage(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
        let real_base_damage = raise_base_damage(g, c);
        abstract_card::calculate_card_damage_base(g, c, mo);
        restore_base_damage(g, c, real_base_damage);
    }

    /// `applyPowers()` (:78-84).
    fn apply_powers(g: &mut Game, c: CardRef) {
        let real_base_damage = raise_base_damage(g, c);
        abstract_card::apply_powers_base(g, c);
        restore_base_damage(g, c, real_base_damage);
    }

    /// `upgrade()` (:92-99). The description lines are text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:87-89): the constructor (`new`)
}
