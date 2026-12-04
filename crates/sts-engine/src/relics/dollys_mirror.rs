//! Java: com/megacrit/cardcrawl/relics/DollysMirror.java
//!
//! A shop relic whose `onEquip` opens a one-card grid over the whole master deck; its `update()`
//! poll obtains a stat-equivalent copy of the pick (unbottled) through a `ShowCardAndObtainEffect`
//! in the overlay stage; the room is INCOMPLETE until then (DESIGN §4.9-§4.10).

use crate::cards::abstract_card;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};
use crate::screens::grid_select_screen;
use crate::ui::cancel_button;
use crate::vfx::card_manip::show_card_and_obtain_effect;

/// `DollysMirror`.
pub struct DollysMirror;

/// The generated id the class registers under (`RelicId::DollysMirror`).
pub const ID: RelicId = RelicId::DollysMirror;

crate::java_fields! {
    /// J:relics/DollysMirror.java:11
    pub struct Fields {
        card_selected: bool = "cardSelected",
    }
}

// `new DollysMirror()` (:13-15): `Relic::make_copy` builds the object from the jar dump; its
// field initialiser is `new_data` below.

impl RelicClass for DollysMirror {
    /// Every override is ported (`onEquip`, `update`).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialiser: `cardSelected = true` (:11).
    fn new_data() -> RelicData {
        RelicData::DollysMirror(Fields {
            card_selected: true,
        })
    }

    /// `onEquip()` (:23-33): `cardSelected = false`; with a screen up the cancel button hidden
    /// and `previousScreen = screen` (the banner is display); the room INCOMPLETE; the grid opens
    /// on the master deck itself (every card, in order) for one card, with no upgrade, transform,
    /// cancel or purge.
    fn on_equip(g: &mut Game, i: usize) {
        Self::f_mut(g, i).card_selected = false;
        if g.ui.is_screen_up {
            // dynamicBanner.hide(): display
            cancel_button::hide(g);
            g.ui.previous_screen = Some(g.ui.screen);
        }
        g.room.phase = RoomPhase::Incomplete;
        let deck: Vec<usize> = (0..g.player.master_deck.len()).collect();
        grid_select_screen::open_master_deck(g, deck, 1, false, false, false, false);
    }

    /// The `update()` poll's guard, `!cardSelected && selectedCards.size() == 1` (:38).
    fn grid_poll_armed(g: &Game, i: usize) -> bool {
        !Self::f(g, i).card_selected && g.ui.grid.deck_selected.len() == 1
    }

    /// `update()` (:36-49) after the base fly-in: `!cardSelected && selectedCards.size() == 1` →
    /// `cardSelected = true`; `c = selectedCards.get(0).makeStatEquivalentCopy()` with the three
    /// bottle flags cleared, obtained through a `ShowCardAndObtainEffect` in `effectList` (its
    /// position is display); `selectedCards.clear()`, the room COMPLETE, `selectedCards.clear()`
    /// again.
    fn update(g: &mut Game, i: usize) {
        if Self::grid_poll_armed(g, i) {
            Self::f_mut(g, i).card_selected = true;
            let i = g.ui.grid.deck_selected[0];
            let mut c =
                abstract_card::make_stat_equivalent_copy_in(g, abstract_card::CardAt::Master(i));
            c.in_bottle_flame = false;
            c.in_bottle_lightning = false;
            c.in_bottle_tornado = false;
            let c = g.cards.push(c);
            let e = show_card_and_obtain_effect::new(g, c);
            g.fx.list.push(e);
            g.ui.grid.selected.clear();
            g.ui.grid.deck_selected.clear();
            g.room.phase = RoomPhase::Complete;
            // gridSelectScreen.selectedCards.clear() (a second time)
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:52-54): the constructor (`new`)
}
