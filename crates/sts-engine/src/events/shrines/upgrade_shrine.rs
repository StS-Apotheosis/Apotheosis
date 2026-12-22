//! Java: com/megacrit/cardcrawl/events/shrines/UpgradeShrine.java — upgrade a card through a
//! grid polled in `update()`, or leave; either choice completes the room.

use crate::cards::{abstract_card, card_group};
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::EventId;
use crate::screens::grid_select_screen;

/// `UpgradeShrine`.
pub struct UpgradeShrine;

/// The generated id the class registers under (`EventId::UpgradeShrine`).
pub const ID: EventId = EventId::UpgradeShrine;

crate::java_enum! {
    /// `UpgradeShrine.CUR_SCREEN` (:92-95).
    pub enum CurScreen { Intro = "INTRO", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance field (:22).
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for UpgradeShrine {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::UpgradeShrine(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `UpgradeShrine()` (:24-33): the first page ([`first_page`]).
    fn construct(g: &mut Game) {
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`first_page`]: the master deck, which no input of
    /// the page can change). The pages after it and the screens over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen != CurScreen::Intro {
            return Err("a page not rebuilt here");
        }
        first_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the COMPLETE page and its upgrade
    /// grid.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok((Self::f(g).screen == CurScreen::Complete).then_some((1, Picker::Upgrade)))
    }

    // `onEnterRoom()` (:36-38): music.

    /// `update()` (:41-52) after `super.update()`: the pick is upgraded.
    fn update(g: &mut Game) {
        if !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() {
            let c = crate::events::deck_selected_uid(g, 0);
            if let Some(i) = card_group::master_card_index(g, c) {
                abstract_card::upgrade_in(g, abstract_card::CardAt::Master(i));
            }
            g.ui.grid.deck_selected.clear();
        }
    }

    /// `buttonEffect(buttonPressed)` (:55-81).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => match button_pressed {
                0 => {
                    Self::f_mut(g).screen = CurScreen::Complete;
                    g.room.phase = RoomPhase::Complete;
                    let cards = card_group::master_deck_upgradable(g);
                    grid_select_screen::open_master_deck(g, cards, 1, true, false, false, false);
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.clear_remaining_options();
                }
                1 => {
                    Self::f_mut(g).screen = CurScreen::Complete;
                    g.room.phase = RoomPhase::Complete;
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

/// The constructor's buttons (:26-32), from the master deck: upgrade (OPTIONS 0; the disabled 3
/// without an upgradable card), leave (1). [`UpgradeShrine::construct`]'s and
/// [`UpgradeShrine::relabel`]'s.
fn first_page(g: &mut Game) {
    let has_upgradable = card_group::master_has_upgradable_cards(g);
    let e = ev_mut(g);
    if has_upgradable {
        e.dialog.add_option(0, &[], false);
    } else {
        e.dialog.add_option(3, &[], true);
    }
    e.dialog.add_option(1, &[], false);
}
