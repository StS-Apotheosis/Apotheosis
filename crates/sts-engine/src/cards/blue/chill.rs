//! Java: com/megacrit/cardcrawl/cards/blue/Chill.java

use crate::actions::Action;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;
use crate::orbs;

/// `Chill`.
pub struct Chill;

/// The generated id the class registers under (`CardId::Chill`).
pub const ID: CardId = CardId::Chill;

// `new Chill()` (:16-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Chill {
    /// Ported in full (wave unit D-r05-06).
    const PORTED: bool = true;

    /// `use(p, m)` (:36-48).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let mut count = 0;
        // `AbstractDungeon.getMonsters().monsters` (:39-43)
        for i in 0..g.mons.list.len() {
            let m = g.mons.list[i].r;
            if !g.mons.get(m).is_dead_or_escaped() {
                count += 1;
            }
        }
        // :45 `i < count * this.magicNumber`, re-evaluated each pass (nothing changes it here)
        for _ in 0..count * g.cards[c].magic {
            let orb = orbs::new(g, OrbId::Frost);
            add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
        }
    }

    /// `upgrade()` (:51-58).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.is_innate = true;
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:61-63): the constructor (`new`)
}
