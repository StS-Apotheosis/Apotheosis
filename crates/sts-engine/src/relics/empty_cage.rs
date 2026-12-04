//! Java: com/megacrit/cardcrawl/relics/EmptyCage.java
//!
//! A boss relic whose `onEquip` removes two purgeable cards: at once with two or fewer, else
//! through a two-card purge grid that its `update()` poll consumes in the overlay stage; the room
//! is INCOMPLETE until then (DESIGN §4.9-§4.10).

use crate::cards::{Card, card_group};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};
use crate::screens::grid_select_screen;
use crate::ui::cancel_button;

/// `EmptyCage`.
pub struct EmptyCage;

/// The generated id the class registers under (`RelicId::EmptyCage`).
pub const ID: RelicId = RelicId::EmptyCage;

crate::java_fields! {
    /// J:relics/EmptyCage.java:13
    pub struct Fields {
        cards_selected: bool = "cardsSelected",
    }
}

// `new EmptyCage()` (:15-17): `Relic::make_copy` builds the object from the jar dump; its field
// initialiser is `new_data` below.

/// `deleteCards(group)` (:59-73) on `group`, the master-deck cards' values (the purgeable group
/// or the grid's selection, taken before any removal): `cardsSelected = true`; per card a
/// `PurgeCardEffect` (display) and `masterDeck.removeCard(card)` (by identity, with the relics'
/// `onMasterDeckChange`); then the room COMPLETE and `selectedCards.clear()`. `untip`, `unhover`
/// and `displayCount` are display.
fn delete_cards(g: &mut Game, i: usize, group: &[Card]) {
    EmptyCage::f_mut(g, i).cards_selected = true;
    for card in group {
        // card.untip(); card.unhover(); topLevelEffects.add(new PurgeCardEffect(…)): display
        card_group::master_deck_remove_card(g, card.uid);
    }
    g.room.phase = RoomPhase::Complete;
    g.ui.grid.selected.clear();
    g.ui.grid.deck_selected.clear();
}

impl RelicClass for EmptyCage {
    /// Every override is ported (`onEquip`, `update`).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialiser: `cardsSelected = true` (:13).
    fn new_data() -> RelicData {
        RelicData::EmptyCage(Fields {
            cards_selected: true,
        })
    }

    /// `onEquip()` (:25-49): `cardsSelected = false`; with a screen up the cancel button hidden
    /// and `previousScreen = screen` (the banner is display); the room INCOMPLETE; `tmp` is the
    /// purgeable cards (`addToTop`: deck order); none → `cardsSelected = true` (the room stays
    /// INCOMPLETE); two or fewer → `deleteCards(tmp)`; else the purge grid (`forPurge`, not
    /// cancellable) over a new purgeable group for two cards.
    fn on_equip(g: &mut Game, i: usize) {
        Self::f_mut(g, i).cards_selected = false;
        if g.ui.is_screen_up {
            // dynamicBanner.hide(): display
            cancel_button::hide(g);
            g.ui.previous_screen = Some(g.ui.screen);
        }
        g.room.phase = RoomPhase::Incomplete;
        let tmp = card_group::master_deck_purgeable(g);
        if tmp.is_empty() {
            Self::f_mut(g, i).cards_selected = true;
        } else if tmp.len() <= 2 {
            let cards: Vec<Card> = tmp
                .iter()
                .map(|&k| g.player.master_deck[k].clone())
                .collect();
            delete_cards(g, i, &cards);
        } else {
            let group = card_group::master_deck_purgeable(g);
            grid_select_screen::open_master_deck(g, group, 2, false, false, false, true);
        }
    }

    /// The `update()` poll's guard, `!cardsSelected && selectedCards.size() == 2` (:54).
    fn grid_poll_armed(g: &Game, i: usize) -> bool {
        !Self::f(g, i).cards_selected && g.ui.grid.deck_selected.len() == 2
    }

    /// `update()` (:52-57) after the base fly-in: `!cardsSelected && selectedCards.size() == 2`
    /// → `deleteCards(selectedCards)`.
    fn update(g: &mut Game, i: usize) {
        if Self::grid_poll_armed(g, i) {
            let cards: Vec<Card> =
                g.ui.grid
                    .deck_selected
                    .iter()
                    .map(|&k| g.player.master_deck[k].clone())
                    .collect();
            delete_cards(g, i, &cards);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   makeCopy (:76-78): the constructor (`new`)
}
