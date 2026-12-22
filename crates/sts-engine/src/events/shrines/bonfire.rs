//! Java: com/megacrit/cardcrawl/events/shrines/Bonfire.java (`Bonfire Elementals`) — offer a
//! card through a purge grid polled in `update()`: a curse gives Spirit Poop (a Circlet with one
//! held), a common or special card heals 5, an uncommon heals to full, a rare adds 10 max HP and
//! heals to full, a basic nothing.

use crate::cards::{CardRef, card_group};
use crate::characters::abstract_player;
use crate::creature::{self, Creature};
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::CardRarity;
use crate::generated::ids::{EventId, RelicId};
use crate::relics::Relic;
use crate::rooms::abstract_room;
use crate::screens::grid_select_screen;

/// `Bonfire` (`Bonfire Elementals`).
pub struct Bonfire;

/// The generated id the class registers under (`EventId::BonfireElementals`).
pub const ID: EventId = EventId::BonfireElementals;

crate::java_enum! {
    /// `Bonfire.CUR_SCREEN` (:141-145).
    pub enum CurScreen { Intro = "INTRO", Choose = "CHOOSE", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance fields (:24-26) in javap order; `offeredCard` is the card picked, which leaves
    /// the master deck in the same poll: Java's object stays live in the field, so the value
    /// moves into the card arena (an event-held card, `held_cards`) and keeps its ordinal.
    pub struct Fields {
        screen: CurScreen = "screen",
        offered_card: Option<CardRef> = "offeredCard",
        card_select: bool = "cardSelect",
    }
}

impl EventClass for Bonfire {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::BonfireElementals(Fields {
            screen: CurScreen::Intro,
            offered_card: None,
            card_select: false,
        })
    }

    /// `Bonfire()` (:28-31): the first page ([`intro_page`]).
    fn construct(g: &mut Game) {
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]). The pages after it and the screens
    /// over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen != CurScreen::Intro {
            return Err("a page not rebuilt here");
        }
        intro_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the CHOOSE page with its purge
    /// grid, and the last page.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        let f = Self::f(g);
        Ok(match f.screen {
            CurScreen::Choose if f.card_select => Some((2, Picker::Purge)),
            CurScreen::Choose => Some((2, Picker::Closed)),
            CurScreen::Complete => Some((1, Picker::Closed)),
            _ => None,
        })
    }

    // `onEnterRoom()` (:34-38): a sound.

    /// `update()` (:41-73) after `super.update()`: the pick is the offering (`selectedCards.
    /// remove(0)`); `setReward(rarity)` (:99-130), then the card leaves the master deck (the
    /// purge effect is display), the button becomes OPTIONS 1 and the screen COMPLETE.
    fn update(g: &mut Game) {
        if Self::f(g).card_select && !g.ui.grid.deck_selected.is_empty() {
            let c = crate::events::deck_selected_uid(g, 0);
            g.ui.grid.deck_selected.remove(0);
            let rarity = card_group::master_card(g, c).map(|card| card.def().rarity);
            if let Some(rarity) = rarity {
                set_reward(g, rarity);
            }
            if let Some(held) = card_group::master_deck_take_card(g, c) {
                Self::f_mut(g).offered_card = Some(held);
            }
            ev_mut(g).dialog.update_option(0, 1, &[], false);
            let f = Self::f_mut(g);
            f.screen = CurScreen::Complete;
            f.card_select = false;
        }
    }

    fn held_cards(g: &Game, visit: &mut dyn FnMut(CardRef)) {
        if let Some(c) = Self::f(g).offered_card {
            visit(c);
        }
    }

    /// `buttonEffect(buttonPressed)` (:76-97).
    fn button_effect(g: &mut Game, _button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                ev_mut(g).dialog.update_option(0, 2, &[], false);
                Self::f_mut(g).screen = CurScreen::Choose;
            }
            CurScreen::Choose => {
                let cards = events::purgeable_without_bottled(g);
                if !cards.is_empty() {
                    grid_select_screen::open_master_deck(g, cards, 1, false, false, false, true);
                    Self::f_mut(g).card_select = true;
                } else {
                    ev_mut(g).dialog.update_option(0, 1, &[], false);
                    Self::f_mut(g).screen = CurScreen::Complete;
                }
            }
            CurScreen::Complete => events::open_map(g),
        }
    }
}

/// The constructor's button (`Bonfire()`, :30): OPTIONS 0. [`Bonfire::construct`]'s and
/// [`Bonfire::relabel`]'s.
fn intro_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(0, &[], false);
}

/// `setReward(rarity)` (:99-130).
fn set_reward(g: &mut Game, rarity: CardRarity) {
    match rarity {
        CardRarity::Curse => {
            if !abstract_player::has_relic(g, RelicId::SpiritPoop) {
                abstract_room::spawn_relic_and_obtain(g, Relic::make_copy(RelicId::SpiritPoop));
            } else {
                abstract_room::spawn_relic_and_obtain(g, Relic::make_copy(RelicId::Circlet));
            }
        }
        CardRarity::Basic => {}
        CardRarity::Common | CardRarity::Special => abstract_player::heal(g, 5),
        CardRarity::Uncommon => {
            let max = g.player.c.max_hp;
            abstract_player::heal(g, max);
        }
        CardRarity::Rare => {
            creature::increase_max_hp(g, Creature::Player, 10, false);
            let max = g.player.c.max_hp;
            abstract_player::heal(g, max);
        }
    }
}
