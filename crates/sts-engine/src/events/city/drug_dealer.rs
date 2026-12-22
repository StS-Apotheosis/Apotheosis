//! Java: com/megacrit/cardcrawl/events/city/DrugDealer.java — J.A.X., or transform two cards
//! (a grid over the purgeable cards, polled in `update()`, the transforms on `miscRng`), or
//! Mutagenic Strength (a Circlet when held).

use crate::cards::{Card, abstract_card, card_group};
use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::CurrentScreen;
use crate::generated::ids::{CardId, EventId, RelicId};
use crate::relics::Relic;
use crate::rng::Stream;
use crate::rooms::abstract_room;
use crate::screens::grid_select_screen;
use crate::vfx::card_manip::show_card_and_obtain_effect;

/// `DrugDealer` (`Drug Dealer`).
pub struct DrugDealer;

/// The generated id the class registers under (`EventId::DrugDealer`).
pub const ID: EventId = EventId::DrugDealer;

crate::java_fields! {
    /// J:events/city/DrugDealer.java:27-28: the class's own `screenNum`, and `cardsSelected`.
    pub struct Fields {
        screen_num: i32 = "screenNum",
        cards_selected: bool = "cardsSelected",
    }
}

impl EventClass for DrugDealer {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::DrugDealer(Fields {
            screen_num: 0,
            cards_selected: false,
        })
    }

    /// `DrugDealer()` (:30-40): J.A.X. (OPTIONS 0; the preview is display); with two or more
    /// purgeable cards (`getPurgeableCards()`, bottled ones included) the transform (1), else its
    /// disabled label (4); the mutagens (2; the relic preview is display).
    fn construct(g: &mut Game) {
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]: the master deck,
    /// which no input of the page can change; its branch is also the transform's disabled flag,
    /// which the reader checks). The pages after it and the screens over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen_num != 0 {
            return Err("a page not rebuilt here");
        }
        first_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the page after a choice and its
    /// two-card grid.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        let f = Self::f(g);
        let picker = if f.cards_selected {
            Picker::Closed
        } else {
            Picker::Pair
        };
        Ok((f.screen_num == 1).then_some((3, picker)))
    }

    /// `buttonEffect(buttonPressed)` (:43-85) on the class's `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                match button_pressed {
                    0 => {
                        let jax = events::new_card(g, CardId::JAX);
                        // logMetricObtainCard, the body text: metrics and display
                        events::obtain_in_effect_list(g, jax);
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 3, &[], false);
                        e.dialog.clear_remaining_options();
                    }
                    1 => {
                        transform(g);
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 3, &[], false);
                        e.dialog.clear_remaining_options();
                    }
                    2 => {
                        let id = if abstract_player::has_relic(g, RelicId::MutagenicStrength) {
                            RelicId::Circlet
                        } else {
                            RelicId::MutagenicStrength
                        };
                        abstract_room::spawn_relic_and_obtain(g, Relic::make_copy(id));
                        // logMetricObtainRelic: metrics
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 3, &[], false);
                        e.dialog.clear_remaining_options();
                    }
                    // logger.info("ERROR: Unhandled case")
                    _ => {}
                }
                Self::f_mut(g).screen_num = 1;
            }
            1 => events::open_map(g),
            _ => {}
        }
    }

    /// `update()` (:88-117) after `super.update()`: while `!cardsSelected`, a selection of two
    /// cards is consumed. `cardsSelected = true`; per selected card in order, `removeCard` from
    /// the master deck, `transformCard(card, false, miscRng)`, and (the screen is never
    /// TRANSFORM) `getTransformedCard().makeCopy()` into `topLevelEffectsQueue` through a
    /// `ShowCardAndObtainEffect(…, false)`: `convergeCards` false (design.md "M3 as built"). Then
    /// the selection is cleared; `rewardPopOutTimer = 0.25F` is readiness only (as Astrolabe's).
    /// `untip`, `unhover`, `displayCount` and the metrics are display. No `isScreenUp` test: the
    /// room's update does not run under the grid.
    fn update(g: &mut Game) {
        if Self::f(g).cards_selected || g.ui.grid.deck_selected.len() != 2 {
            return;
        }
        Self::f_mut(g).cards_selected = true;
        let cards: Vec<Card> =
            g.ui.grid
                .deck_selected
                .iter()
                .map(|&k| g.player.master_deck[k].clone())
                .collect();
        for card in &cards {
            card_group::master_deck_remove_card(g, card.uid);
            let transformed = abstract_dungeon::transform_card(g, card, false, Stream::MiscRng);
            if g.error.is_some() {
                return;
            }
            if g.ui.screen != CurrentScreen::Transform
                && let Some(t) = transformed
            {
                let copy = abstract_card::make_copy_in(g, abstract_card::CardAt::Arena(t));
                let copy = g.cards.push(copy);
                let e = show_card_and_obtain_effect::with_converge(g, copy, false);
                g.fx.top_level_queue.push(e);
            }
        }
        g.ui.grid.deck_selected.clear();
        // getCurrRoom().rewardPopOutTimer = 0.25F: readiness only
    }
}

/// `transform()` (:119-127): the grid over `getPurgeableCards()` (bottled cards included) for two
/// cards, with no upgrade, transform, cancel or purge flag; with a screen up, `previousScreen =
/// screen` first (the banner is display).
fn transform(g: &mut Game) {
    let cards = card_group::master_deck_purgeable(g);
    if g.ui.is_screen_up {
        // dynamicBanner.hide(): display
        g.ui.previous_screen = Some(g.ui.screen);
    }
    grid_select_screen::open_master_deck(g, cards, 2, false, false, false, false);
}

/// The constructor's buttons (`DrugDealer()`, :32-39), from the master deck: J.A.X. (OPTIONS 0);
/// with two or more purgeable cards (`getPurgeableCards()`, bottled ones included) the transform
/// (1), else its disabled label (4); the mutagens (2). [`DrugDealer::construct`]'s and
/// [`DrugDealer::relabel`]'s.
fn first_page(g: &mut Game) {
    let purgeable = card_group::master_deck_purgeable(g).len();
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[], false);
    if purgeable >= 2 {
        d.add_option(1, &[], false);
    } else {
        d.add_option(4, &[], true);
    }
    d.add_option(2, &[], false);
}
