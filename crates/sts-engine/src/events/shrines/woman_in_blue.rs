//! Java: com/megacrit/cardcrawl/events/shrines/WomanInBlue.java (`The Woman in Blue`) — buy one,
//! two or three potions (20, 30, 40 gold; `potionRng`) through the COMBAT_REWARD screen, or leave
//! (at A15+ for 5% of the max HP as HP loss).

use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::{DamageType, RoomPhase};
use crate::generated::ids::EventId;
use crate::helpers::potion_helper;
use crate::num::jceil;
use crate::rooms::abstract_room;
use crate::screens::combat_reward_screen;

/// `WomanInBlue` (`The Woman in Blue`).
pub struct WomanInBlue;

/// The generated id the class registers under (`EventId::TheWomanInBlue`).
pub const ID: EventId = EventId::TheWomanInBlue;

crate::java_enum! {
    /// `WomanInBlue.CurScreen` (:108-111).
    pub enum CurScreen { Intro = "INTRO", Result = "RESULT" }
}

crate::java_fields! {
    /// The instance field (:26); the costs and the punch percentage are static.
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

/// `MathUtils.ceil(maxHealth * 0.05F)` (javap: i2f, fmul 0.05f, MathUtils.ceil).
fn punch(g: &Game) -> i32 {
    jceil(g.player.c.max_hp as f32 * 0.05)
}

impl EventClass for WomanInBlue {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::TheWomanInBlue(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `WomanInBlue()` (:28-39): `noCardsInRewards = true`, then the first page
    /// ([`intro_page`]).
    fn construct(g: &mut Game) {
        ev_mut(g).no_cards_in_rewards = true;
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]). At A15+ the leave button's HP loss
    /// is the max HP's at the build (`MathUtils.ceil(maxHealth * 0.05F)`, :35, kept in no field),
    /// which a Fruit Juice drunk on the page moves: rebuilt from the max HP now
    /// ([`Relabelled::LiveValue`]); below A15 every number is a constant. The pages after it and
    /// the screens over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen != CurScreen::Intro {
            return Err("a page not rebuilt here");
        }
        intro_page(g);
        Ok(if g.ascension_level >= 15 {
            Relabelled::LiveValue
        } else {
            Relabelled::Exact
        })
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the RESULT page under its potions'
    /// reward screen.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok((Self::f(g).screen == CurScreen::Result).then_some((4, Picker::Reward)))
    }

    /// `buttonEffect(buttonPressed)` (:42-95).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                match button_pressed {
                    0..=2 => {
                        let n = button_pressed + 1;
                        abstract_player::lose_gold(g, 10 + 10 * n);
                        g.room.rewards.clear();
                        for _ in 0..n {
                            let p = potion_helper::get_random_potion(g);
                            abstract_room::add_potion_object_to_rewards(g, p);
                        }
                        g.room.phase = RoomPhase::Complete;
                        combat_reward_screen::open(g);
                    }
                    // case 3: screen shake and sound (cosmetic); at A15+ the HP loss.
                    3 if g.ascension_level >= 15 => {
                        let amt = punch(g);
                        let mut info = DamageInfo::new(None, amt, DamageType::HpLoss);
                        abstract_player::damage(g, &mut info);
                    }
                    _ => {}
                }
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(4, &[], false);
                Self::f_mut(g).screen = CurScreen::Result;
            }
            CurScreen::Result => events::open_map(g),
        }
    }
}

/// The constructor's buttons (:31-38): the three buys (OPTIONS 0, 1, 2 with 20, 30, 40) and leave
/// (4; at A15+ 5 with the HP loss, [`punch`]). [`WomanInBlue::construct`]'s and
/// [`WomanInBlue::relabel`]'s.
fn intro_page(g: &mut Game) {
    let punch = punch(g);
    let a15 = g.ascension_level >= 15;
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[20], false);
    d.add_option(1, &[30], false);
    d.add_option(2, &[40], false);
    if a15 {
        d.add_option(5, &[punch], false);
    } else {
        d.add_option(4, &[], false);
    }
}
