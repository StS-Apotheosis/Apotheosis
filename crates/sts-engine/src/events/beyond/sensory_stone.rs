//! Java: com/megacrit/cardcrawl/events/beyond/SensoryStone.java — after a first page, recall one,
//! two (5 HP) or three (10 HP) memories: that many colorless card rewards
//! (`new RewardItem(CardColor.COLORLESS)`, drawn at the click and shown on the reward screen at
//! once), whose screen closes back to the event's last page (`ui::proceed_button`: not a combat
//! event).
//!
//! Nothing is pre-rolled. The memory's text is drawn on `miscRng` (`getRandomMemory`, a draw only).
//! Each reward is up to 3 colorless cards (4 with Question Card), redrawn while one repeats, so an
//! O9 mask allowing Sensory Stone keeps 3 colorless cards per rarity, plus 1 with Question Card
//! (`ContentMask::act_closed`, act 3).

use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::{DamageType, RoomPhase};
use crate::generated::ids::EventId;
use crate::rewards::reward_item::RewardItem;
use crate::rooms::abstract_room;
use crate::screens::combat_reward_screen;
use crate::{rng, site};

/// `SensoryStone`.
pub struct SensoryStone;

/// The generated id the class registers under (`EventId::SensoryStone`).
pub const ID: EventId = EventId::SensoryStone;

crate::java_enum! {
    /// `SensoryStone.CurScreen` (:124-129).
    pub enum CurScreen { Intro = "INTRO", Intro2 = "INTRO_2", Accept = "ACCEPT", Leave = "LEAVE" }
}

crate::java_fields! {
    /// J:events/beyond/SensoryStone.java:28-29 (the texts are static).
    pub struct Fields {
        screen: CurScreen = "screen",
        choice: i32 = "choice",
    }
}

impl EventClass for SensoryStone {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::SensoryStone(Fields {
            screen: CurScreen::Intro,
            choice: 0,
        })
    }

    /// `SensoryStone()` (:31-35): `noCardsInRewards = true`; one button (OPTIONS 5).
    fn construct(g: &mut Game) {
        ev_mut(g).no_cards_in_rewards = true;
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]). The memories' page through the
    /// button's own builder ([`memory_page`]); the reward screens after it are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Intro2 => memory_page(g),
            _ => return Err("unexpected dialog page"),
        }
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the LEAVE page under its card
    /// rewards.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok((Self::f(g).screen == CurScreen::Leave).then_some((4, Picker::Reward)))
    }

    // `onEnterRoom()` (:38-42): a sound.

    /// `buttonEffect(buttonPressed)` (:45-88). The body texts and the metrics are display and
    /// metrics.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                memory_page(g);
                Self::f_mut(g).screen = CurScreen::Intro2;
            }
            CurScreen::Intro2 => {
                get_random_memory(g);
                match button_pressed {
                    0 => {
                        Self::f_mut(g).screen = CurScreen::Accept;
                        Self::f_mut(g).choice = 1;
                        reward(g, 1);
                        ev_mut(g).dialog.update_option(0, 4, &[], false);
                    }
                    1 => {
                        Self::f_mut(g).screen = CurScreen::Accept;
                        Self::f_mut(g).choice = 2;
                        reward(g, 2);
                        hp_loss(g, 5);
                        ev_mut(g).dialog.update_option(0, 4, &[], false);
                    }
                    2 => {
                        Self::f_mut(g).screen = CurScreen::Accept;
                        Self::f_mut(g).choice = 3;
                        reward(g, 3);
                        hp_loss(g, 10);
                        ev_mut(g).dialog.update_option(0, 4, &[], false);
                    }
                    _ => {}
                }
                ev_mut(g).dialog.clear_remaining_options();
            }
            CurScreen::Accept => {
                // :82-84 unreachable (`reward` leaves the screen LEAVE): the rewards again, then
                // the fall-through to `openMap()`.
                let choice = Self::f(g).choice;
                reward(g, choice);
                events::open_map(g);
            }
            CurScreen::Leave => events::open_map(g),
        }
    }
}

/// `getRandomMemory()` (:90-98): the four memories shuffled with `new
/// Random(miscRng.randomLong())`, the first one the body's text: the draw is the logic.
fn get_random_memory(g: &mut Game) {
    let _seed = rng!(
        g,
        MiscRng.random_long(),
        site!("SensoryStone#getRandomMemory")
    );
}

/// `reward(num)` (:100-110): the room's rewards cleared, `num` colorless card rewards
/// (`addCardReward(new RewardItem(COLORLESS))`), the room COMPLETE, the reward screen open,
/// `screen = LEAVE`.
fn reward(g: &mut Game, num: i32) {
    g.room.rewards.clear();
    for _ in 0..num {
        let Some(item) = RewardItem::colorless(g) else {
            return;
        };
        abstract_room::add_card_reward(g, item);
    }
    g.room.phase = RoomPhase::Complete;
    combat_reward_screen::open(g);
    SensoryStone::f_mut(g).screen = CurScreen::Leave;
}

/// `player.damage(new DamageInfo(null, amount, DamageType.HP_LOSS))`.
fn hp_loss(g: &mut Game, amount: i32) {
    let mut info = DamageInfo::new(None, amount, DamageType::HpLoss);
    abstract_player::damage(g, &mut info);
}

/// The constructor's button (`SensoryStone()`, :34): one (OPTIONS 5). [`SensoryStone::
/// construct`]'s and [`SensoryStone::relabel`]'s.
fn intro_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(5, &[], false);
}

/// Rebuild the visible options from the stored fields, including their original costs.
fn memory_page(g: &mut Game) {
    // :50-53 one memory (OPTIONS 0), two for 5 HP (1 with 5), three for 10 (2 with 10).
    let e = ev_mut(g);
    e.dialog.update_option(0, 0, &[], false);
    e.dialog.add_option(1, &[5], false);
    e.dialog.add_option(2, &[10], false);
}
