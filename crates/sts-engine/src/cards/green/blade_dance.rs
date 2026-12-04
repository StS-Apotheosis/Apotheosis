//! Java: com/megacrit/cardcrawl/cards/green/BladeDance.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `BladeDance`.
pub struct BladeDance;

/// The generated id the class registers under (`CardId::BladeDance`).
pub const ID: CardId = CardId::BladeDance;

// `new BladeDance()` (:15-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for BladeDance {
    /// Everything it creates (MakeTempCardInHandAction, Shiv) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        // `new Shiv()`: the constructor reads the game (Accuracy).
        let shiv = abstract_card::new_card(g, CardId::Shiv);
        let shiv = g.cards.push(shiv);
        let a = MakeTempCardInHandAction::new(g, shiv, magic);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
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
