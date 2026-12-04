//! Java: com/megacrit/cardcrawl/cards/red/RecklessCharge.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `RecklessCharge`.
pub struct RecklessCharge;

/// The generated id the class registers under (`CardId::RecklessCharge`).
pub const ID: CardId = CardId::RecklessCharge;

// `new RecklessCharge()` (:18-32): the constructor's values come from the jar dump (`CardDef`);
// `cardsToPreview = new Dazed()` (:31) is display.

impl CardClass for RecklessCharge {
    /// Everything it creates (DamageAction, MakeTempCardInDrawPileAction and its
    /// ShowCardAndAddToDrawPileEffect, Dazed) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38): the hit, then a Dazed shuffled into the draw pile (`randomSpot`,
    /// `autoPosition`).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let dazed = abstract_card::make_copy(CardId::Dazed, &mut g.ids);
        let dazed = g.cards.push(dazed);
        let a = MakeTempCardInDrawPileAction::new4(dazed, 1, true, true);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
