//! Java: com/megacrit/cardcrawl/events/shrines/GoldShrine.java (`Golden Shrine`) — pray for 100
//! gold (50 at A15+), desecrate for 275 gold and Regret, or leave.

use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId};

/// `GoldShrine` (`Golden Shrine`).
pub struct GoldShrine;

/// The generated id the class registers under (`EventId::GoldenShrine`).
pub const ID: EventId = EventId::GoldenShrine;

crate::java_enum! {
    /// `GoldShrine.CUR_SCREEN` (:107-110).
    pub enum CurScreen { Intro = "INTRO", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance fields (:24, :29) in javap order (the amounts are static).
    pub struct Fields {
        gold_amt: i32 = "goldAmt",
        screen: CurScreen = "screen",
    }
}

impl EventClass for GoldShrine {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::GoldenShrine(Fields {
            gold_amt: 0,
            screen: CurScreen::Intro,
        })
    }

    /// `GoldShrine()` (:31-42): the gold by ascension; pray (OPTIONS 0 with the gold), desecrate
    /// (2, the Regret preview), leave (3).
    fn construct(g: &mut Game) {
        Self::f_mut(g).gold_amt = if g.ascension_level >= 15 { 50 } else { 100 };
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]). The COMPLETE page has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Complete => ev_mut(g).dialog.add_option(3, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:45-47): music. `update()` (:50-55): a second (room dialog) buttonEffect
    // check, a no-op.

    /// `buttonEffect(buttonPressed)` (:58-95).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => match button_pressed {
                0 => {
                    Self::f_mut(g).screen = CurScreen::Complete;
                    ev_mut(g).dialog.update_option(0, 3, &[], false);
                    // RainingGoldEffect: cosmetic
                    let gold = Self::f(g).gold_amt;
                    abstract_player::gain_gold(g, gold);
                    ev_mut(g).dialog.clear_remaining_options();
                }
                1 => {
                    Self::f_mut(g).screen = CurScreen::Complete;
                    let curse = events::new_card(g, CardId::Regret);
                    abstract_player::gain_gold(g, 275);
                    events::obtain_in_effect_list(g, curse);
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 3, &[], false);
                    e.dialog.clear_remaining_options();
                }
                2 => {
                    Self::f_mut(g).screen = CurScreen::Complete;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 3, &[], false);
                    e.dialog.clear_remaining_options();
                }
                _ => {}
            },
            CurScreen::Complete => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`GoldShrine()`, :36-41), from the field `goldAmt`: pray (OPTIONS 0
/// with the gold), desecrate (2, the Regret preview), leave (3). [`GoldShrine::construct`]'s and
/// [`GoldShrine::relabel`]'s.
fn intro_page(g: &mut Game) {
    let gold = GoldShrine::f(g).gold_amt;
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[gold], false);
    d.add_option(2, &[], false);
    d.add_option(3, &[], false);
}
