//! Java: com/megacrit/cardcrawl/cards/blue/Reboot.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::shuffle_action::ShuffleAction;
use crate::actions::defect::shuffle_all_action::ShuffleAllAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::card_group::Pile;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Reboot`.
pub struct Reboot;

/// The generated id the class registers under (`CardId::Reboot`).
pub const ID: CardId = CardId::Reboot;

// `new Reboot()` (:17-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Reboot {
    /// Everything it creates (ShuffleAllAction, ShuffleAction, DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-39).
    /// The hand and the discard pile into the draw pile, the draw pile shuffled
    /// (`ShuffleAction(drawPile, false)`: every known position forgotten), then the draw.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let a = ShuffleAllAction::new(g);
        add_to_bottom(g, Action::ShuffleAll(a));
        add_to_bottom(g, Action::Shuffle(ShuffleAction::new(Pile::Draw, false)));
        let magic = g.cards[c].magic;
        let a = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(a));
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:42-44): the constructor (`new`)
}
