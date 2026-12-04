//! Java: com/megacrit/cardcrawl/cards/colorless/MasterOfStrategy.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `MasterOfStrategy`.
pub struct MasterOfStrategy;

/// The generated id the class registers under (`CardId::MasterOfStrategy`).
pub const ID: CardId = CardId::MasterOfStrategy;

// `new MasterOfStrategy()` (:14-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for MasterOfStrategy {
    /// Ported in full (M3 track X): everything it creates (DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let d = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:37-39): the constructor (`new`)
}
