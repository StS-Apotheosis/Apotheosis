//! Java: com/megacrit/cardcrawl/cards/purple/EmptyMind.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::actions::watcher::not_stance_check_action::NotStanceCheckAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::{CardId, StanceId};
use crate::monsters::MonRef;

/// `EmptyMind`.
pub struct EmptyMind;

/// The generated id the class registers under (`CardId::EmptyMind`).
pub const ID: CardId = CardId::EmptyMind;

// `new EmptyMind()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for EmptyMind {
    /// Everything it creates (DrawCardAction, NotStanceCheckAction, ChangeStanceAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-40).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :37 `new DrawCardAction(magicNumber)`: no source
        let magic = g.cards[c].magic;
        let a = DrawCardAction::new(g, None, magic, false);
        add_to_bottom(g, Action::DrawCard(a));
        // :38 VFXAction(EmptyStanceEffect, 0.1F): a placeholder, queued when the stance is not Neutral
        let a = NotStanceCheckAction::new(
            StanceId::Neutral.java_id(),
            Action::cosmetic(CosmeticClass::Vfx),
        );
        add_to_bottom(g, Action::NotStanceCheck(a));
        let a = ChangeStanceAction::new(StanceId::Neutral);
        add_to_bottom(g, Action::ChangeStance(a));
    }

    /// `upgrade()` (:43-50).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // :47-48 rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:53-55): the constructor (`new`)
}
