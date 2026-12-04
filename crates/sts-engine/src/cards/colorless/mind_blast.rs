//! Java: com/megacrit/cardcrawl/cards/colorless/MindBlast.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `MindBlast`.
pub struct MindBlast;

/// The generated id the class registers under (`CardId::MindBlast`).
pub const ID: CardId = CardId::MindBlast;

// `new MindBlast()` (:19-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for MindBlast {
    /// Ported in full (M3 track X): everything it creates (VFXAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-41): a `VFXAction(MindblastEffect)` that occupies a queue slot, then the
    /// hit, NORMAL whatever `damageTypeForTurn` is.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let damage = g.cards[c].damage;
        let info = DamageInfo::new(Some(Creature::Player), damage, DamageType::Normal);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `applyPowers()` (:44-49): `baseDamage` is the draw pile's size, then the base body.
    fn apply_powers(g: &mut Game, c: CardRef) {
        g.cards[c].base_damage = g.player.draw.len() as i32;
        abstract_card::apply_powers_base(g, c);
        // rawDescription, initializeDescription: text
    }

    /// `calculateCardDamage(mo)` (:52-56): the base body only.
    fn calculate_card_damage(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
        abstract_card::calculate_card_damage_base(g, c, mo);
        // rawDescription, initializeDescription: text
    }

    /// `upgrade()` (:59-65).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:68-70): the constructor (`new`)
}
