//! Java: com/megacrit/cardcrawl/cards/red/WildStrike.java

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

/// `WildStrike`.
pub struct WildStrike;

/// The generated id the class registers under (`CardId::WildStrike`).
pub const ID: CardId = CardId::WildStrike;

// `new WildStrike()` (:18-33): the constructor's values come from the jar dump (`CardDef`);
// `cardsToPreview = new Wound()` (:32) is display.

impl CardClass for WildStrike {
    /// Everything it creates (DamageAction, MakeTempCardInDrawPileAction and its
    /// ShowCardAndAddToDrawPileEffect, Wound) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-39): the hit, then a Wound shuffled into the draw pile (`randomSpot`,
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
        let wound = abstract_card::make_copy(CardId::Wound, &mut g.ids);
        let wound = g.cards.push(wound);
        let a = MakeTempCardInDrawPileAction::new4(wound, 1, true, true);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 5);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
