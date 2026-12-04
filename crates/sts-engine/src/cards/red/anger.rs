//! Java: com/megacrit/cardcrawl/cards/red/Anger.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Anger`.
pub struct Anger;

/// The generated id the class registers under (`CardId::Anger`).
pub const ID: CardId = CardId::Anger;

// `new Anger()` (:20-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Anger {
    /// Everything it creates (DamageAction, VFXAction, MakeTempCardInDiscardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-40). The copy is made here, when `use` evaluates the action's argument
    /// (`this.makeStatEquivalentCopy()`, a new object and uuid); the action then puts a further
    /// stat-equivalent copy of that template into the discard pile.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // :38 VFXAction(p, VerticalAuraEffect, 0.0F): a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let copy = abstract_card::make_stat_equivalent_copy_in(g, abstract_card::CardAt::Arena(c));
        let copy = g.cards.push(copy);
        let a = MakeTempCardInDiscardAction::new(copy, 1);
        add_to_bottom(g, Action::MakeTempCardInDiscard(a));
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
