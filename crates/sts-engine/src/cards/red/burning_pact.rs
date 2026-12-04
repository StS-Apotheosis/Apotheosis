//! Java: com/megacrit/cardcrawl/cards/red/BurningPact.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::exhaust_action::ExhaustAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `BurningPact`.
pub struct BurningPact;

/// The generated id the class registers under (`CardId::BurningPact`).
pub const ID: CardId = CardId::BurningPact;

// `new BurningPact()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for BurningPact {
    /// Ported in full (M2, T3).
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // new ExhaustAction(1, false): (amount, canPickZero)
        add_to_bottom(
            g,
            Action::Exhaust(ExhaustAction::new(1, false, false, false)),
        );
        let magic = g.cards[c].magic;
        let a = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
