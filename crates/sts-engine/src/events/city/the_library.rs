//! Java: com/megacrit/cardcrawl/events/city/TheLibrary.java — read (pick one of twenty distinct
//! cards rolled on `cardRng`, from a grid over the new cards, polled in `update()`) or sleep
//! (heal a third of the max HP, a fifth at A15+).

use crate::cards::abstract_card;
use crate::creature::{self, Creature};
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::helpers::card_library;
use crate::num::jround;
use crate::relics;
use crate::rng::Stream;
use crate::screens::grid_select_screen;

/// `TheLibrary` (`The Library`).
pub struct TheLibrary;

/// The generated id the class registers under (`EventId::TheLibrary`).
pub const ID: EventId = EventId::TheLibrary;

/// How many cards the book offers (:66).
pub const BOOK_CARDS: usize = 20;

crate::java_fields! {
    /// J:events/city/TheLibrary.java:24-28 (the heal percents are static): the class's own
    /// `screenNum`, `pickCard`, `healAmt`.
    pub struct Fields {
        screen_num: i32 = "screenNum",
        pick_card: bool = "pickCard",
        heal_amt: i32 = "healAmt",
    }
}

impl EventClass for TheLibrary {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::TheLibrary(Fields {
            screen_num: 0,
            pick_card: false,
            heal_amt: 0,
        })
    }

    /// `TheLibrary()` (:30-40): `healAmt = MathUtils.round(maxHealth * 0.2F)` at A15+, `* 0.33F`
    /// below (javap: i2f, fmul, MathUtils.round); read (OPTIONS 0), sleep (1 with the heal).
    fn construct(g: &mut Game) {
        let max_hp = g.player.c.max_hp as f32;
        let heal_amt = if g.ascension_level >= 15 {
            jround(max_hp * 0.2)
        } else {
            jround(max_hp * 0.33)
        };
        Self::f_mut(g).heal_amt = heal_amt;
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]: the field `healAmt`,
    /// the max HP's at the build). Both choices leave one button on page 1, under the cards' grid
    /// too.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        let fields = Self::f(g);
        if g.ui.screen == crate::generated::enums::CurrentScreen::Grid {
            let grid = &g.ui.grid;
            if fields.screen_num != 1
                || !fields.pick_card
                || grid.num_cards != 1
                || grid.for_upgrade
                || grid.for_transform
                || grid.for_purge
                || grid.is_just_for_confirming
                || grid.confirm_screen_up
                || grid.arena_target.as_ref().map(Vec::len) != Some(BOOK_CARDS)
            {
                return Err("inconsistent Library book grid");
            }
        }
        match fields.screen_num {
            0 => first_page(g),
            1 => ev_mut(g).dialog.add_option(3, &[], false),
            _ => return Err("unknown Library page"),
        }
        Ok(Relabelled::Exact)
    }

    /// `update()` (:43-51) after `super.update()`: once the grid closed with its pick, a
    /// `makeCopy()` of the picked card is obtained through a `ShowCardAndObtainEffect` on
    /// `effectList` and the selection is cleared (`pickCard` stays set). The metrics are display.
    fn update(g: &mut Game) {
        if Self::f(g).pick_card && !g.ui.is_screen_up && !g.ui.grid.selected.is_empty() {
            let picked = g.ui.grid.selected[0];
            let copy = abstract_card::make_copy_in(g, abstract_card::CardAt::Arena(picked));
            let c = g.cards.push(copy);
            events::obtain_in_effect_list(g, c);
            g.ui.grid.selected.clear();
        }
    }

    /// `buttonEffect(buttonPressed)` (:54-111) on the class's `screenNum`. The body texts
    /// (`getBook()`'s unseeded `MathUtils.random(2)` among them) are display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => match button_pressed {
                0 => {
                    Self::f_mut(g).screen_num = 1;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 3, &[], false);
                    e.dialog.clear_remaining_options();
                    Self::f_mut(g).pick_card = true;
                    let Some(group) = read_book(g) else {
                        return;
                    };
                    // `open(group, 1, OPTIONS[4], false)`: forTransform false, canCancel true,
                    // forPurge false (J:screens/select/GridCardSelectScreen.java:516-522).
                    grid_select_screen::open_arena(g, group, 1, false, false, true, false);
                }
                _ => {
                    let amt = Self::f(g).heal_amt;
                    creature::heal(g, Creature::Player, amt, true);
                    // logMetricHeal: metrics
                    Self::f_mut(g).screen_num = 1;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 3, &[], false);
                    e.dialog.clear_remaining_options();
                }
            },
            _ => events::open_map(g),
        }
    }
}

/// The book's group (:64-95): twenty times `getCard(rollRarity()).makeCopy()` (the rarity on
/// `cardRng` with `cardBlizzRandomizer`, the card on `cardRng`), drawn again while the group
/// holds a card of its id (the scan restarts after each redraw); `group.contains(card)` never
/// holds for a new copy. Each card goes through every relic's `onPreviewObtainCard` and then
/// `group.addToBottom(card)`, which inserts at index 0 (J:cards/CardGroup.java), so the group
/// is in reverse order of drawing. `markCardAsSeen` is profile. `None` when the episode stopped
/// (an empty pool, where Java's `random(-1)` throws).
fn read_book(g: &mut Game) -> Option<Vec<crate::cards::CardRef>> {
    let mut group: Vec<crate::cards::CardRef> = Vec::with_capacity(BOOK_CARDS);
    for _ in 0..BOOK_CARDS {
        let mut id = draw(g)?;
        let mut contains_dupe = true;
        while contains_dupe {
            contains_dupe = false;
            if group.iter().any(|&c| g.cards[c].id == id) {
                contains_dupe = true;
                id = draw(g)?;
            }
        }
        let card = card_library::get_card_make_copy_in(g, id);
        let c = g.cards.push(card);
        let mut r = 0;
        while r < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_preview_obtain_card(g, r, c);
            r += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), r);
        }
        group.insert(0, c);
    }
    Some(group)
}

/// `AbstractDungeon.getCard(AbstractDungeon.rollRarity())` (J:dungeons/AbstractDungeon.java:
/// 1601-1615, 1707-1724): the id of the pool's card (its `makeCopy()` is the caller's).
fn draw(g: &mut Game) -> Option<crate::generated::ids::CardId> {
    let rarity = abstract_dungeon::roll_rarity(g);
    events::get_card_or_stop(g, rarity, Stream::CardRng)
}

/// The constructor's buttons (`TheLibrary()`, :38-39), from the field `healAmt`: read (OPTIONS
/// 0), sleep (1 with the heal). [`TheLibrary::construct`]'s and [`TheLibrary::relabel`]'s.
fn first_page(g: &mut Game) {
    let heal_amt = TheLibrary::f(g).heal_amt;
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[], false);
    d.add_option(1, &[heal_amt], false);
}
