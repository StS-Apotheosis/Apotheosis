//! Java: com/megacrit/cardcrawl/cards/blue/Coolheaded.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;
use crate::orbs;

/// `Coolheaded`.
pub struct Coolheaded;

/// The generated id the class registers under (`CardId::Coolheaded`).
pub const ID: CardId = CardId::Coolheaded;

// `new Coolheaded()` (:16-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Coolheaded {
    /// Ported in full (wave unit D-r05-06).
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let orb = orbs::new(g, OrbId::Frost);
        add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
        let magic = g.cards[c].magic;
        let d = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:41-48).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:51-53): the constructor (`new`)
}
