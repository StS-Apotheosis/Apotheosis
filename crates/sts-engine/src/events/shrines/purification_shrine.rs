//! Java: com/megacrit/cardcrawl/events/shrines/PurificationShrine.java (`Purifier`) — remove a
//! card through a purge grid polled in `update()`, or leave.

use crate::cards::card_group;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::screens::grid_select_screen;

/// `PurificationShrine` (`Purifier`).
pub struct PurificationShrine;

/// The generated id the class registers under (`EventId::Purifier`).
pub const ID: EventId = EventId::Purifier;

crate::java_enum! {
    /// `PurificationShrine.CUR_SCREEN` (:85-88).
    pub enum CurScreen { Intro = "INTRO", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance field (:20).
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for PurificationShrine {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Purifier(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `PurificationShrine()` (:22-26): the first page ([`first_page`]).
    fn construct(g: &mut Game) {
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`first_page`]). The pages after it and the screens
    /// over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen != CurScreen::Intro {
            return Err("a page not rebuilt here");
        }
        first_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the COMPLETE page and its purge
    /// grid.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok((Self::f(g).screen == CurScreen::Complete).then_some((1, Picker::Purge)))
    }

    // `onEnterRoom()` (:29-31): music.

    /// `update()` (:34-44) after `super.update()`: the pick leaves the deck.
    fn update(g: &mut Game) {
        if !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() {
            let c = crate::events::deck_selected_uid(g, 0);
            card_group::master_deck_remove_card(g, c);
            g.ui.grid.deck_selected.clear();
        }
    }

    /// `buttonEffect(buttonPressed)` (:47-74).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => match button_pressed {
                0 => {
                    Self::f_mut(g).screen = CurScreen::Complete;
                    let cards = events::purgeable_without_bottled(g);
                    grid_select_screen::open_master_deck(g, cards, 1, false, false, false, true);
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.clear_remaining_options();
                }
                1 => {
                    Self::f_mut(g).screen = CurScreen::Complete;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.clear_remaining_options();
                }
                _ => {}
            },
            CurScreen::Complete => events::open_map(g),
        }
    }
}

/// The constructor's buttons (:24-25): OPTIONS 0 and 1. [`PurificationShrine::construct`]'s and
/// [`PurificationShrine::relabel`]'s.
fn first_page(g: &mut Game) {
    let e = ev_mut(g);
    e.dialog.add_option(0, &[], false);
    e.dialog.add_option(1, &[], false);
}
