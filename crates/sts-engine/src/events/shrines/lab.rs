//! Java: com/megacrit/cardcrawl/events/shrines/Lab.java — three potions (two at A15+) on
//! `potionRng` through the COMBAT_REWARD screen (no card reward: `noCardsInRewards`).

use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::EventId;
use crate::helpers::potion_helper;
use crate::rooms::abstract_room;
use crate::screens::combat_reward_screen;

/// `Lab`.
pub struct Lab;

/// The generated id the class registers under (`EventId::Lab`).
pub const ID: EventId = EventId::Lab;

crate::java_enum! {
    /// `Lab.CUR_SCREEN` (:64-67).
    pub enum CurScreen { Intro = "INTRO", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance field (:20).
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for Lab {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Lab(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `Lab()` (:22-26): `noCardsInRewards = true`, then the first page ([`first_page`]).
    fn construct(g: &mut Game) {
        ev_mut(g).no_cards_in_rewards = true;
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`first_page`]). Its one button opens the potions'
    /// reward screen, whose Proceed is the map: no later page of the dialog.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen != CurScreen::Intro {
            return Err("a page not rebuilt here");
        }
        first_page(g);
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:29-33): a sound.

    /// `buttonEffect(buttonPressed)` (:36-55): the dialog hides, the room's rewards become the
    /// potions, phase COMPLETE, `combatRewardScreen.open()`.
    fn button_effect(g: &mut Game, _button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                ev_mut(g).dialog.hide();
                g.room.rewards.clear();
                let p = potion_helper::get_random_potion(g);
                abstract_room::add_potion_object_to_rewards(g, p);
                let p = potion_helper::get_random_potion(g);
                abstract_room::add_potion_object_to_rewards(g, p);
                if g.ascension_level < 15 {
                    let p = potion_helper::get_random_potion(g);
                    abstract_room::add_potion_object_to_rewards(g, p);
                }
                Self::f_mut(g).screen = CurScreen::Complete;
                g.room.phase = RoomPhase::Complete;
                combat_reward_screen::open(g);
            }
            CurScreen::Complete => events::open_map(g),
        }
    }
}

/// The constructor's button (:25): OPTIONS 0. [`Lab::construct`]'s and [`Lab::relabel`]'s.
fn first_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(0, &[], false);
}
