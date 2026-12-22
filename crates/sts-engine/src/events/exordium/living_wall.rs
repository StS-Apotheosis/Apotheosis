//! Java: com/megacrit/cardcrawl/events/exordium/LivingWall.java — forget (remove), change
//! (transform on `miscRng`) or grow (upgrade) one card through a grid polled in `update()`.

use crate::cards::{abstract_card, card_group};
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::rng::Stream;
use crate::screens::grid_select_screen;

/// `LivingWall`.
pub struct LivingWall;

/// The generated id the class registers under (`EventId::LivingWall`).
pub const ID: EventId = EventId::LivingWall;

crate::java_enum! {
    /// `LivingWall.Choice` (:139-143).
    pub enum Choice { Forget = "FORGET", Change = "CHANGE", Grow = "GROW" }
}

crate::java_enum! {
    /// `LivingWall.CurScreen` (:145-148).
    pub enum CurScreen { Intro = "INTRO", Result = "RESULT" }
}

crate::java_fields! {
    /// The instance fields (:23-25) in javap order; `choice` starts null.
    pub struct Fields {
        screen: CurScreen = "screen",
        pick_card: bool = "pickCard",
        choice: Option<Choice> = "choice",
    }
}

impl EventClass for LivingWall {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::LivingWall(Fields {
            screen: CurScreen::Intro,
            pick_card: false,
            choice: None,
        })
    }

    /// `LivingWall()` (:27-36): the buttons ([`intro_page`]).
    fn construct(g: &mut Game) {
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]: the master deck, which no input of
    /// the page can change). The pages after it and the screens over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen != CurScreen::Intro {
            return Err("a page not rebuilt here");
        }
        intro_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the RESULT page and the grid of the
    /// button pressed.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        let f = Self::f(g);
        if f.screen != CurScreen::Result {
            return Ok(None);
        }
        let picker = match f.choice {
            Some(Choice::Forget) => Picker::Purge,
            Some(Choice::Change) => Picker::Transform,
            Some(Choice::Grow) => Picker::Upgrade,
            None => return Err("a selection without a choice"),
        };
        Ok(Some((6, if f.pick_card { picker } else { Picker::Closed })))
    }

    // `onEnterRoom()` (:39-43): a sound.

    /// `update()` (:46-76) after `super.update()`: with a pick pending and the grid closed, the
    /// selection is forgotten (removed), changed (removed, transformed on `miscRng`, the result
    /// obtained through `effectList`) or grown (upgraded; `bottledCardUpgradeCheck` is text).
    fn update(g: &mut Game) {
        if Self::f(g).pick_card && !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() {
            let c = crate::events::deck_selected_uid(g, 0);
            match Self::f(g).choice {
                Some(Choice::Forget) => {
                    // CARD_EXHAUST, PurgeCardEffect: cosmetic
                    card_group::master_deck_remove_card(g, c);
                }
                Some(Choice::Change) => {
                    if let Some(card) = card_group::master_card(g, c).cloned() {
                        card_group::master_deck_remove_card(g, c);
                        if let Some(t) =
                            abstract_dungeon::transform_card(g, &card, false, Stream::MiscRng)
                        {
                            events::obtain_in_effect_list(g, t);
                        }
                    }
                }
                Some(Choice::Grow) => {
                    // UpgradeShineEffect: cosmetic
                    if let Some(i) = card_group::master_card_index(g, c) {
                        abstract_card::upgrade_in(g, abstract_card::CardAt::Master(i));
                    }
                }
                None => {}
            }
            g.ui.grid.deck_selected.clear();
            Self::f_mut(g).pick_card = false;
        }
    }

    /// `buttonEffect(buttonPressed)` (:79-129): the choice and its grid (none when the group it
    /// checks is empty), then the result screen with one button (OPTIONS 6).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                match button_pressed {
                    0 => {
                        Self::f_mut(g).choice = Some(Choice::Forget);
                        let cards = events::purgeable_without_bottled(g);
                        if !cards.is_empty() {
                            grid_select_screen::open_master_deck(
                                g, cards, 1, false, false, false, true,
                            );
                        }
                    }
                    1 => {
                        Self::f_mut(g).choice = Some(Choice::Change);
                        let cards = events::purgeable_without_bottled(g);
                        if !cards.is_empty() {
                            grid_select_screen::open_master_deck(
                                g, cards, 1, false, true, false, false,
                            );
                        }
                    }
                    _ => {
                        Self::f_mut(g).choice = Some(Choice::Grow);
                        // The guard reads the purgeable group; the grid opens on the upgradable
                        // one (:115-116).
                        if !events::purgeable_without_bottled(g).is_empty() {
                            let cards = card_group::master_deck_upgradable(g);
                            grid_select_screen::open_master_deck(
                                g, cards, 1, true, false, false, false,
                            );
                        }
                    }
                }
                Self::f_mut(g).pick_card = true;
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(6, &[], false);
                Self::f_mut(g).screen = CurScreen::Result;
            }
            CurScreen::Result => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`LivingWall()`, :29-35), from the master deck: forget (OPTIONS 0),
/// change (1), and grow (2), disabled as 7 without an upgradable card
/// (`masterDeck.hasUpgradableCards()`). [`LivingWall::construct`]'s and [`LivingWall::relabel`]'s.
fn intro_page(g: &mut Game) {
    let has_upgradable = card_group::master_has_upgradable_cards(g);
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[], false);
    d.add_option(1, &[], false);
    if has_upgradable {
        d.add_option(2, &[], false);
    } else {
        d.add_option(7, &[], true);
    }
}
