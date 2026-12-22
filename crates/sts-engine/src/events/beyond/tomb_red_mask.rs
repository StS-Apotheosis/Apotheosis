//! Java: com/megacrit/cardcrawl/events/beyond/TombRedMask.java — with the Red Mask, wear it for
//! 222 gold; without it, pay all your gold for the Red Mask; or leave (the map opens at once).

use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{EventId, RelicId};
use crate::relics::Relic;
use crate::rooms::abstract_room;

/// `TombRedMask` (`Tomb of Lord Red Mask`).
pub struct TombRedMask;

/// The generated id the class registers under (`EventId::TombOfLordRedMask`).
pub const ID: EventId = EventId::TombOfLordRedMask;

/// `GOLD_AMT` (:18).
pub const GOLD_AMT: i32 = 222;

crate::java_enum! {
    /// `TombRedMask.CurScreen` (:76-79).
    pub enum CurScreen { Intro = "INTRO", Result = "RESULT" }
}

crate::java_fields! {
    /// J:events/beyond/TombRedMask.java:22 (the gold and the texts are static).
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for TombRedMask {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::TombOfLordRedMask(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `TombRedMask()` (:24-34): with the Red Mask, wear it (OPTIONS 0); without it, the disabled
    /// wear button (1) and the offer of every gold piece held (2 with the gold; its Red Mask
    /// preview, a `new RedMask()`, is display); leave (4).
    fn construct(g: &mut Game) {
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]: the relics and the gold, which no
    /// input of the page can change). The RESULT page has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Result => ev_mut(g).dialog.add_option(4, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    /// `buttonEffect(buttonPressed)` (:37-65). The body texts, the RainingGoldEffect and the
    /// metrics are display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                if button_pressed == 0 {
                    abstract_player::gain_gold(g, GOLD_AMT);
                } else if button_pressed == 1 && !abstract_player::has_relic(g, RelicId::RedMask) {
                    let r = Relic::make_copy(RelicId::RedMask);
                    let gold = g.player.c.gold;
                    abstract_player::lose_gold(g, gold);
                    abstract_room::spawn_relic_and_obtain(g, r);
                } else {
                    // :52-55 leave: the map opens at once, then the dialog is reset (twice).
                    events::open_map(g);
                    let e = ev_mut(g);
                    e.dialog.clear_all_dialogs();
                    e.dialog.add_option(4, &[], false);
                    // logMetricIgnored: metrics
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

/// The constructor's buttons (`TombRedMask()`, :26-33), from the relics and the gold: with the Red
/// Mask, wear it (OPTIONS 0); without it, the disabled wear button (1) and the offer of every
/// gold piece held (2 with the gold); leave (4). [`TombRedMask::construct`]'s and
/// [`TombRedMask::relabel`]'s.
fn intro_page(g: &mut Game) {
    let has_mask = abstract_player::has_relic(g, RelicId::RedMask);
    let gold = g.player.c.gold;
    let d = &mut ev_mut(g).dialog;
    if has_mask {
        d.add_option(0, &[], false);
    } else {
        d.add_option(1, &[], true);
        d.add_option(2, &[gold], false);
    }
    d.add_option(4, &[], false);
}
