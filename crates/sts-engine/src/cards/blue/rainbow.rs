//! Java: com/megacrit/cardcrawl/cards/blue/Rainbow.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;
use crate::orbs;

/// `Rainbow`.
pub struct Rainbow;

/// The generated id the class registers under (`CardId::Rainbow`).
pub const ID: CardId = CardId::Rainbow;

// `new Rainbow()` (:19-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Rainbow {
    /// Ported in full (wave unit D-r05-06).
    const PORTED: bool = true;

    /// `use(p, m)` (:37-42).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // :38 VFXAction(RainbowCardEffect): a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let orb = orbs::new(g, OrbId::Lightning);
        add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
        let orb = orbs::new(g, OrbId::Frost);
        add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
        let orb = orbs::new(g, OrbId::Dark);
        add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
    }

    /// `upgrade()` (:50-57).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.exhaust = false;
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
