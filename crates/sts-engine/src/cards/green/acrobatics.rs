//! Java: com/megacrit/cardcrawl/cards/green/Acrobatics.java

use crate::actions::Action;
use crate::actions::common::discard_action::DiscardAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Acrobatics`.
pub struct Acrobatics;

/// The generated id the class registers under (`CardId::Acrobatics`).
pub const ID: CardId = CardId::Acrobatics;

// `new Acrobatics()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Acrobatics {
    /// Everything it creates (DrawCardAction, DiscardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let d = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(d));
        // `new DiscardAction(p, p, 1, false)`: the four-argument constructor passes
        // `endTurn = false` (J:actions/common/DiscardAction.java:22-24).
        let a = DiscardAction::new(Creature::Player, Some(Creature::Player), 1, false, false);
        add_to_bottom(g, Action::Discard(a));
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
