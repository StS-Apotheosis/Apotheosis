//! Java: com/megacrit/cardcrawl/events/shrines/Duplicator.java — the one-time shrine of Acts 2-3
//! (`getShrine` in TheCity or TheBeyond, J:dungeons/AbstractDungeon.java:2040-2042): pray for a
//! copy of one deck card (a grid over the whole master deck, no cancel), or leave.

use crate::cards::abstract_card;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::screens::grid_select_screen;

/// `Duplicator`.
pub struct Duplicator;

/// The generated id the class registers under (`EventId::Duplicator`).
pub const ID: EventId = EventId::Duplicator;

crate::java_fields! {
    /// J:events/shrines/Duplicator.java:18. `screenNum` is the class's own, shadowing the base
    /// field.
    pub struct Fields {
        screen_num: i32 = "screenNum",
    }
}

impl EventClass for Duplicator {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Duplicator(Fields { screen_num: 0 })
    }

    /// `Duplicator()` (:23-27): the first page ([`first_page`]).
    fn construct(g: &mut Game) {
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]). The pages after it
    /// and the screens over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen_num != 0 {
            return Err("a page not rebuilt here");
        }
        first_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the last page and its one-card
    /// grid.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok((Self::f(g).screen_num == 2).then_some((1, Picker::Single)))
    }

    // `onEnterRoom()` (:30-32): the shrine music.

    /// `update()` (:35-48) after `super.update()`: once the grid closed with its pick, a
    /// `makeStatEquivalentCopy()` of the card, out of every bottle, obtained through a
    /// `ShowCardAndObtainEffect` on `effectList`; the selection cleared. The metrics are metrics.
    fn update(g: &mut Game) {
        if !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() {
            let i = g.ui.grid.deck_selected[0];
            let mut c =
                abstract_card::make_stat_equivalent_copy_in(g, abstract_card::CardAt::Master(i));
            c.in_bottle_flame = false;
            c.in_bottle_lightning = false;
            c.in_bottle_tornado = false;
            let c = g.cards.push(c);
            events::obtain_in_effect_list(g, c);
            g.ui.grid.deck_selected.clear();
        }
    }

    /// `buttonEffect(buttonPressed)` (:51-78) on the class's `screenNum`. The body texts are
    /// display; the metrics are metrics.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => match button_pressed {
                0 => {
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.clear_remaining_options();
                    use_(g);
                    Self::f_mut(g).screen_num = 2;
                }
                1 => {
                    Self::f_mut(g).screen_num = 2;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.clear_remaining_options();
                }
                _ => {}
            },
            // :70-72 unreachable: nothing sets 1.
            1 => Self::f_mut(g).screen_num = 2,
            2 => events::open_map(g),
            _ => {}
        }
    }
}

/// The constructor's buttons (`Duplicator()`, :25-26): pray (OPTIONS 0), leave (1).
/// [`Duplicator::construct`]'s and [`Duplicator::relabel`]'s.
fn first_page(g: &mut Game) {
    let e = ev_mut(g);
    e.dialog.add_option(0, &[], false);
    e.dialog.add_option(1, &[], false);
}

/// `use()` (:80-82): `gridSelectScreen.open(masterDeck, 1, OPTIONS[2], false, false, false,
/// false)`: a plain grid over the whole master deck (the deck itself, not a copy), no cancel.
fn use_(g: &mut Game) {
    let all: Vec<usize> = (0..g.player.master_deck.len()).collect();
    grid_select_screen::open_master_deck(g, all, 1, false, false, false, false);
}
