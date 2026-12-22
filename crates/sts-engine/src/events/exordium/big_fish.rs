//! Java: com/megacrit/cardcrawl/events/exordium/BigFish.java — three choices: a heal of a third
//! of the max HP, +5 max HP, or Regret plus a random screenless relic (the relic's tier on
//! `relicRng`).

use crate::creature::{self, Creature};
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId};
use crate::rooms::abstract_room;

/// `BigFish`.
pub struct BigFish;

/// The generated id the class registers under (`EventId::BigFish`).
pub const ID: EventId = EventId::BigFish;

crate::java_enum! {
    /// `BigFish.CurScreen` (:86-89).
    pub enum CurScreen { Intro = "INTRO", Result = "RESULT" }
}

crate::java_fields! {
    /// The instance fields (:26-28) in javap order (`MAX_HP_AMT` is static).
    pub struct Fields {
        heal_amt: i32 = "healAmt",
        screen: CurScreen = "screen",
    }
}

impl EventClass for BigFish {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::BigFish(Fields {
            heal_amt: 0,
            screen: CurScreen::Intro,
        })
    }

    /// `BigFish()` (:30-36): `healAmt = maxHealth / 3` (Java int division), the three options
    /// ([`intro_page`]).
    fn construct(g: &mut Game) {
        let heal_amt = g.player.c.max_hp.wrapping_div(3);
        Self::f_mut(g).heal_amt = heal_amt;
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]: the field `healAmt`, the max HP's at
    /// the build, so a Fruit Juice drunk on the page since does not move it). The RESULT page has
    /// one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Result => ev_mut(g).dialog.add_option(5, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    /// `buttonEffect(buttonPressed)` (:39-69).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                match button_pressed {
                    // `player.heal(healAmt, true)`: AbstractCreature's two-argument heal.
                    0 => {
                        let amt = Self::f(g).heal_amt;
                        creature::heal(g, Creature::Player, amt, true);
                    }
                    1 => creature::increase_max_hp(g, Creature::Player, 5, true),
                    _ => {
                        // `AbstractCard c = new Regret()` (a card object: its ids), the relic,
                        // then `CardLibrary.getCopy(c.cardID)` obtained and the relic spawned.
                        let _c = events::new_card(g, CardId::Regret);
                        let tier = abstract_dungeon::return_random_relic_tier(g);
                        let r = abstract_dungeon::return_random_screenless_relic(g, tier);
                        let copy = events::new_card(g, CardId::Regret);
                        events::obtain_in_effect_list(g, copy);
                        abstract_room::spawn_relic_and_obtain(g, r);
                    }
                }
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(5, &[], false);
                Self::f_mut(g).screen = CurScreen::Result;
            }
            CurScreen::Result => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`BigFish()`, :33-35), from the field `healAmt`: OPTIONS 0 with the
/// heal, 2 with 5 (`MAX_HP_AMT`), 4 with the Regret preview. [`BigFish::construct`]'s and
/// [`BigFish::relabel`]'s.
fn intro_page(g: &mut Game) {
    let heal_amt = BigFish::f(g).heal_amt;
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[heal_amt], false);
    d.add_option(2, &[5], false);
    d.add_option(4, &[], false);
}
