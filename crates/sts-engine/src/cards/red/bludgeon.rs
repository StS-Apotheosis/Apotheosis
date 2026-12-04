//! Java: com/megacrit/cardcrawl/cards/red/Bludgeon.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Bludgeon`.
pub struct Bludgeon;

/// The generated id the class registers under (`CardId::Bludgeon`).
pub const ID: CardId = CardId::Bludgeon;

// `new Bludgeon()` (:19-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Bludgeon {
    /// Everything it creates (VFXAction, WaitAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-42).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // :37 VFXAction(WeightyImpactEffect): a queue slot
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        // :40 WaitAction(0.8F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:45-50).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 10);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:53-55): the constructor (`new`)
}
