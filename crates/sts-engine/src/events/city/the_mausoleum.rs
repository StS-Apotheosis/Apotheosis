//! Java: com/megacrit/cardcrawl/events/city/TheMausoleum.java — open the coffin for a random
//! screenless relic and, half the time (always at A15+), Writhe; or leave.

use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId};
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `TheMausoleum` (`The Mausoleum`).
pub struct TheMausoleum;

/// The generated id the class registers under (`EventId::TheMausoleum`).
pub const ID: EventId = EventId::TheMausoleum;

crate::java_enum! {
    /// `TheMausoleum.CurScreen` (:104-107).
    pub enum CurScreen { Intro = "INTRO", Result = "RESULT" }
}

crate::java_fields! {
    /// J:events/city/TheMausoleum.java:23-26 (the percents are static).
    pub struct Fields {
        screen: CurScreen = "screen",
        percent: i32 = "percent",
    }
}

impl EventClass for TheMausoleum {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::TheMausoleum(Fields {
            screen: CurScreen::Intro,
            percent: 0,
        })
    }

    /// `TheMausoleum()` (:28-38): `percent` 100 at A15+, else 50; open (OPTIONS 0 with the
    /// percent; the Writhe preview is display), leave (2).
    fn construct(g: &mut Game) {
        let percent = if g.ascension_level >= 15 { 100 } else { 50 };
        Self::f_mut(g).percent = percent;
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]: the field `percent`). The RESULT page
    /// has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Result => ev_mut(g).dialog.add_option(2, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:41-45): a sound. `update()` (:48-50) is `super.update()` alone.

    /// `buttonEffect(buttonPressed)` (:53-92).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                if button_pressed == 0 {
                    // `miscRng.randomBoolean()` is drawn at every level; A15+ then forces true.
                    let mut result = rng!(
                        g,
                        MiscRng.random_boolean(),
                        site!("TheMausoleum#buttonEffect")
                    );
                    if g.ascension_level >= 15 {
                        result = true;
                    }
                    if result {
                        let curse = events::new_card(g, CardId::Writhe);
                        events::obtain_in_effect_list(g, curse);
                    }
                    // sound, rumble: display
                    let tier = abstract_dungeon::return_random_relic_tier(g);
                    let r = abstract_dungeon::return_random_screenless_relic(g, tier);
                    abstract_room::spawn_relic_and_obtain(g, r);
                    // the metrics' `new Writhe()` and logMetric*: metrics
                }
                // else: the body text and logMetricIgnored
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(2, &[], false);
                Self::f_mut(g).screen = CurScreen::Result;
            }
            CurScreen::Result => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`TheMausoleum()`, :36-37), from the field `percent`: open
/// (OPTIONS 0 with the percent), leave (2). [`TheMausoleum::construct`]'s and
/// [`TheMausoleum::relabel`]'s.
fn intro_page(g: &mut Game) {
    let percent = TheMausoleum::f(g).percent;
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[percent], false);
    d.add_option(2, &[], false);
}
