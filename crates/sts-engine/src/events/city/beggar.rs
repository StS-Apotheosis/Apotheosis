//! Java: com/megacrit/cardcrawl/events/city/Beggar.java — give the beggar 75 gold for a card
//! removal (a purge grid, no cancel, polled in `update()`), or leave. `getEvent` offers it only
//! with 75 gold (J:dungeons/AbstractDungeon.java:2094-2095), so the disabled label is unreachable
//! from the event list.

use crate::cards::card_group;
use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::screens::grid_select_screen;

/// `Beggar`.
pub struct Beggar;

/// The generated id the class registers under (`EventId::Beggar`).
pub const ID: EventId = EventId::Beggar;

/// `GOLD_COST` (:18).
pub const GOLD_COST: i32 = 75;

crate::java_enum! {
    /// `Beggar.CurScreen` (:96-100).
    pub enum CurScreen { Intro = "INTRO", Leave = "LEAVE", GaveMoney = "GAVE_MONEY" }
}

crate::java_fields! {
    /// J:events/city/Beggar.java:17 (the costs and texts are static). The class uses the base
    /// `screenNum` nowhere.
    pub struct Fields {
        screen: Option<CurScreen> = "screen",
    }
}

impl EventClass for Beggar {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    /// `screen` has no initialiser (null until the constructor's last line).
    fn new_data() -> EventData {
        EventData::Beggar(Fields { screen: None })
    }

    /// `Beggar()` (:24-36): with 75 gold the offer (OPTIONS 0 with 75), else its disabled label
    /// (2 with 75; `isDisabled = gold < 75` in both); leave (5); `hasDialog`, `hasFocus`;
    /// `screen = INTRO`.
    fn construct(g: &mut Game) {
        intro_page(g);
        let e = ev_mut(g);
        e.has_dialog = true;
        e.has_focus = true;
        Self::f_mut(g).screen = Some(CurScreen::Intro);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]: the gold, which no input of the page
    /// can change; its branch is also the offer's disabled flag, which the reader checks). The
    /// pages after it and the screens over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen != Some(CurScreen::Intro) {
            return Err("a page not rebuilt here");
        }
        intro_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the page after the gold is given,
    /// and the last page with its purge grid.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok(match Self::f(g).screen {
            Some(CurScreen::GaveMoney) => Some((4, Picker::Closed)),
            Some(CurScreen::Leave) => Some((5, Picker::Purge)),
            _ => None,
        })
    }

    /// `update()` (:39-50) after `super.update()`: once the purge grid closed with its pick, the
    /// card leaves the master deck (the sound, the metrics and the `PurgeCardEffect` on
    /// `topLevelEffects` are display), the selection is cleared and the map opens.
    fn update(g: &mut Game) {
        if !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() {
            let c = events::deck_selected_uid(g, 0);
            card_group::master_deck_remove_card(g, c);
            g.ui.grid.deck_selected.clear();
            events::open_map(g);
        }
    }

    /// `buttonEffect(buttonPressed)` (:53-84).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        // A switch on a null `screen` throws in Java; the constructor always sets it.
        let screen = Self::f(g)
            .screen
            .expect("Beggar.screen is set by the constructor");
        match screen {
            CurScreen::Intro => {
                if button_pressed == 0 {
                    // loadImage, the body text: display
                    abstract_player::lose_gold(g, GOLD_COST);
                    let e = ev_mut(g);
                    e.dialog.clear_all_dialogs();
                    e.dialog.add_option(4, &[], false);
                    Self::f_mut(g).screen = Some(CurScreen::GaveMoney);
                } else {
                    let e = ev_mut(g);
                    e.dialog.clear_all_dialogs();
                    e.dialog.add_option(5, &[], false);
                    Self::f_mut(g).screen = Some(CurScreen::Leave);
                    // logMetricIgnored: metrics
                }
            }
            CurScreen::GaveMoney => {
                // `open(getGroupWithoutBottledCards(getPurgeableCards()), 1, OPTIONS[6], false,
                // false, false, true)`: a purge grid without cancel.
                let cards = events::purgeable_without_bottled(g);
                grid_select_screen::open_master_deck(g, cards, 1, false, false, false, true);
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(5, &[], false);
                Self::f_mut(g).screen = Some(CurScreen::Leave);
            }
            CurScreen::Leave => {
                let e = ev_mut(g);
                e.dialog.update_option(0, 5, &[], false);
                e.dialog.clear_remaining_options();
                events::open_map(g);
            }
        }
    }
}

/// The constructor's buttons (`Beggar()`, :26-32), from the gold: with 75 gold the offer (OPTIONS
/// 0 with 75), else its disabled label (2 with 75; `isDisabled = gold < 75` in both); leave (5).
/// [`Beggar::construct`]'s and [`Beggar::relabel`]'s.
fn intro_page(g: &mut Game) {
    let gold = g.player.c.gold;
    let d = &mut ev_mut(g).dialog;
    if gold >= GOLD_COST {
        d.add_option(0, &[GOLD_COST], gold < GOLD_COST);
    } else {
        d.add_option(2, &[GOLD_COST], gold < GOLD_COST);
    }
    d.add_option(5, &[], false);
}
