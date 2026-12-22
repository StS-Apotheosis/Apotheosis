//! Java: com/megacrit/cardcrawl/events/shrines/NoteForYourself.java — take the stored card (the
//! pinned profile's note: Iron Wave, no upgrades) into the deck and store one of your own
//! through a grid polled in `update()`, or leave.

use crate::canonical::fields::MasterCard;
use crate::cards::{CardRef, card_group};
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::{CardId, EventId};
use crate::relics;
use crate::screens::grid_select_screen;

/// `NoteForYourself`.
pub struct NoteForYourself;

/// The generated id the class registers under (`EventId::NoteForYourself`).
pub const ID: EventId = EventId::NoteForYourself;

/// The pinned profile's `NOTE_CARD` and `NOTE_UPGRADE` (data/profile/profile.json: "Iron Wave",
/// 0).
pub const NOTE_CARD: CardId = CardId::IronWave;
pub const NOTE_UPGRADE: i32 = 0;

crate::java_enum! {
    /// `NoteForYourself.CUR_SCREEN` (:115-119).
    pub enum CurScreen { Intro = "INTRO", Choose = "CHOOSE", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance fields (:20-24) in javap order. `saveCard` (the stored card, written to the
    /// profile's NOTE_CARD at the room transition, J:dungeons/AbstractDungeon.java:1799-1820,
    /// which the pinned profile does not keep) is the removed master card: the oracle gate's
    /// `UNDECLARED_ALLOWED`.
    pub struct Fields {
        obtain_card: Option<CardRef> = "obtainCard",
        save_card: MasterCard = "saveCard" [undeclared],
        card_select: bool = "cardSelect",
        screen: CurScreen = "screen",
    }
}

impl EventClass for NoteForYourself {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::NoteForYourself(Fields {
            obtain_card: None,
            save_card: MasterCard(None),
            card_select: false,
            screen: CurScreen::Intro,
        })
    }

    /// `NoteForYourself()` (:26-30): one button (OPTIONS 0), `initializeObtainCard()` (:95-106:
    /// `CardLibrary.getCard(NOTE_CARD).makeCopy()`, upgraded NOTE_UPGRADE times).
    fn construct(g: &mut Game) {
        intro_page(g);
        let c = events::new_card(g, NOTE_CARD);
        // The pinned profile's NOTE_UPGRADE is 0: the loop body never runs.
        #[allow(clippy::reversed_empty_ranges)]
        for _ in 0..NOTE_UPGRADE {
            crate::cards::abstract_card::upgrade_in(
                g,
                crate::cards::abstract_card::CardAt::Arena(c),
            );
        }
        Self::f_mut(g).obtain_card = Some(c);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]; the card offered next is the field
    /// `obtainCard`). The CHOOSE page has two buttons; the COMPLETE page and the grid over it are
    /// [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Choose => offer_page(g),
            _ => return Err("unexpected dialog page"),
        }
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the COMPLETE page and the grid of
    /// the card to leave.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        let f = Self::f(g);
        let picker = if f.card_select {
            Picker::Single
        } else {
            Picker::Closed
        };
        Ok((f.screen == CurScreen::Complete).then_some((4, picker)))
    }

    /// `update()` (:84-93) after `super.update()`: the pick leaves the deck and becomes the note.
    fn update(g: &mut Game) {
        if Self::f(g).card_select && !g.ui.grid.deck_selected.is_empty() {
            let c = crate::events::deck_selected_uid(g, 0);
            g.ui.grid.deck_selected.remove(0);
            card_group::master_deck_remove_card(g, c);
            let f = Self::f_mut(g);
            f.save_card = MasterCard(Some(c));
            f.card_select = false;
        }
    }

    /// `buttonEffect(buttonPressed)` (:33-81): the offer (OPTIONS 1 with the card's name and its
    /// preview, 3); taking it runs the relics' `onObtainCard`, `masterDeck.addToTop`,
    /// `onMasterDeckChange` and opens a plain one-card grid (no cancel) over the deck without its
    /// bottled cards; either way the room is COMPLETE with the proceed button (4).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                offer_page(g);
                Self::f_mut(g).screen = CurScreen::Choose;
            }
            CurScreen::Choose => {
                Self::f_mut(g).screen = CurScreen::Complete;
                g.room.phase = RoomPhase::Complete;
                if button_pressed == 0
                    && let Some(c) = Self::f(g).obtain_card
                {
                    let mut i = 0;
                    while i < g.player.relics.len() {
                        let cme_len = g.player.relics.len();
                        relics::on_obtain_card(g, i, c);
                        i += 1;
                        crate::cme_guard!(cme_len, g.player.relics.len(), i);
                    }
                    let value = g.cards[c].clone();
                    card_group::master_deck_add_to_top(g, value);
                    let mut i = 0;
                    while i < g.player.relics.len() {
                        let cme_len = g.player.relics.len();
                        relics::on_master_deck_change(g, i);
                        i += 1;
                        crate::cme_guard!(cme_len, g.player.relics.len(), i);
                    }
                    Self::f_mut(g).card_select = true;
                    let cards = events::purgeable_without_bottled(g);
                    grid_select_screen::open_master_deck(g, cards, 1, false, false, false, false);
                }
                let e = ev_mut(g);
                e.dialog.update_option(0, 4, &[], false);
                e.dialog.clear_remaining_options();
                Self::f_mut(g).screen = CurScreen::Complete;
                g.room.phase = RoomPhase::Complete;
            }
            CurScreen::Complete => events::open_map(g),
        }
    }

    fn held_cards(g: &Game, visit: &mut dyn FnMut(CardRef)) {
        if let Some(c) = Self::f(g).obtain_card {
            visit(c);
        }
    }
}

/// The constructor's button (:28): OPTIONS 0. [`NoteForYourself::construct`]'s and
/// [`NoteForYourself::relabel`]'s.
fn intro_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(0, &[], false);
}

/// Show the offered card and the option to leave.
fn offer_page(g: &mut Game) {
    let e = ev_mut(g);
    e.dialog.update_option(0, 1, &[], false);
    e.dialog.add_option(3, &[], false);
}
