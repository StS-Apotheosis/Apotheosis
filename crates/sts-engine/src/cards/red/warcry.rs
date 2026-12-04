//! Java: com/megacrit/cardcrawl/cards/red/Warcry.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::put_on_deck_action::PutOnDeckAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Warcry`.
pub struct Warcry;

/// The generated id the class registers under (`CardId::Warcry`).
pub const ID: CardId = CardId::Warcry;

// `new Warcry()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Warcry {
    /// Ported in full (M2, T3).
    const PORTED: bool = true;

    /// `use(p, m)` (:36-40).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // VFXAction(p, ShockWaveEffect, 0.5F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let magic = g.cards[c].magic;
        let a = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(a));
        let a = PutOnDeckAction::new(Creature::Player, Some(Creature::Player), 1, false);
        add_to_bottom(g, Action::PutOnDeck(a));
    }

    /// `upgrade()` (:43-50): the description is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:53-55): the constructor (`new`)
}
