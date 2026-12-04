//! Java: com/megacrit/cardcrawl/cards/red/HeavyBlade.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::ids::{CardId, PowerId};
use crate::monsters::MonRef;
use crate::powers::PowerRef;

/// `HeavyBlade`.
pub struct HeavyBlade;

/// The generated id the class registers under (`CardId::HeavyBlade`).
pub const ID: CardId = CardId::HeavyBlade;

// `new HeavyBlade()` (:20-35): the constructor's values come from the jar dump (`CardDef`).

/// The prologue of both overrides (:48-51, :61-64): the player's Strength power object (the
/// first with that id), its `amount` multiplied by `magicNumber` in place (Java int arithmetic).
fn scale_strength(g: &mut Game, c: CardRef) -> Option<PowerRef> {
    let strength = get_power(g, Creature::Player, PowerId::Strength);
    if let Some(s) = strength {
        g.powers[s].amount = g.powers[s].amount.wrapping_mul(g.cards[c].magic);
    }
    strength
}

/// The epilogue (:54-56, :67-69): the amount divided back, reading `magicNumber` again.
fn unscale_strength(g: &mut Game, c: CardRef, strength: Option<PowerRef>) {
    if let Some(s) = strength {
        g.powers[s].amount = g.powers[s].amount.wrapping_div(g.cards[c].magic);
    }
}

impl CardClass for HeavyBlade {
    /// Everything it creates (VFXAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:38-44).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // :40 VFXAction(VerticalImpactEffect): a queue slot
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `applyPowers()` (:47-57): the base body with the Strength amount scaled in place.
    fn apply_powers(g: &mut Game, c: CardRef) {
        let strength = scale_strength(g, c);
        abstract_card::apply_powers_base(g, c);
        unscale_strength(g, c, strength);
    }

    /// `calculateCardDamage(mo)` (:60-70): likewise around the base body.
    fn calculate_card_damage(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
        let strength = scale_strength(g, c);
        abstract_card::calculate_card_damage_base(g, c, mo);
        unscale_strength(g, c, strength);
    }

    /// `upgrade()` (:73-80). The description lines are text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:83-85): the constructor (`new`)
}
