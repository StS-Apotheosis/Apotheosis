//! Java: com/megacrit/cardcrawl/events/shrines/Transmogrifier.java (`Transmorgrifier`) —
//! transform a card on `miscRng` through a grid polled in `update()`, or leave.

use crate::cards::card_group;
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::rng::Stream;
use crate::screens::grid_select_screen;

/// `Transmogrifier` (`Transmorgrifier`).
pub struct Transmogrifier;

/// The generated id the class registers under (`EventId::Transmorgrifier`).
pub const ID: EventId = EventId::Transmorgrifier;

crate::java_enum! {
    /// `Transmogrifier.CUR_SCREEN` (:87-90).
    pub enum CurScreen { Intro = "INTRO", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance field (:21).
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for Transmogrifier {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Transmorgrifier(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `Transmogrifier()` (:23-27): the first page ([`first_page`]).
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

    /// Not Java (the state reader; [`EventClass::page_under`]): the COMPLETE page and its transform
    /// grid.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok((Self::f(g).screen == CurScreen::Complete).then_some((1, Picker::Transform)))
    }

    // `onEnterRoom()` (:30-32): music.

    /// `update()` (:35-46) after `super.update()`: the pick leaves the deck, is transformed on
    /// `miscRng` and the result is obtained through `effectsQueue`.
    fn update(g: &mut Game) {
        if !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() {
            let c = crate::events::deck_selected_uid(g, 0);
            if let Some(card) = card_group::master_card(g, c).cloned() {
                card_group::master_deck_remove_card(g, c);
                if let Some(t) = abstract_dungeon::transform_card(g, &card, false, Stream::MiscRng)
                {
                    events::obtain_in_effects_queue(g, t);
                }
            }
            g.ui.grid.deck_selected.clear();
        }
    }

    /// `buttonEffect(buttonPressed)` (:49-76).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => match button_pressed {
                0 => {
                    Self::f_mut(g).screen = CurScreen::Complete;
                    let cards = events::purgeable_without_bottled(g);
                    grid_select_screen::open_master_deck(g, cards, 1, false, true, false, false);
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

/// The constructor's buttons (:25-26): OPTIONS 0 and 1. [`Transmogrifier::construct`]'s and
/// [`Transmogrifier::relabel`]'s.
fn first_page(g: &mut Game) {
    let e = ev_mut(g);
    e.dialog.add_option(0, &[], false);
    e.dialog.add_option(1, &[], false);
}
