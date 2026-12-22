//! Java: com/megacrit/cardcrawl/events/beyond/SecretPortal.java — the one-time event of TheBeyond
//! (`getShrine` once `CardCrawlGame.playtime >= 800`, pinned true: R-PORTAL, DESIGN §4.12): take
//! the portal straight to the act's boss room, or leave.

use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::EventId;
use crate::map;
use crate::rooms::RoomClass;

/// `SecretPortal`.
pub struct SecretPortal;

/// The generated id the class registers under (`EventId::SecretPortal`).
pub const ID: EventId = EventId::SecretPortal;

crate::java_enum! {
    /// `SecretPortal.CurScreen` (:85-89).
    pub enum CurScreen { Intro = "INTRO", Accept = "ACCEPT", Leave = "LEAVE" }
}

crate::java_fields! {
    /// J:events/beyond/SecretPortal.java:23 (the texts are static).
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for SecretPortal {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::SecretPortal(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `SecretPortal()` (:25-29): take the portal (OPTIONS 0), leave (1).
    fn construct(g: &mut Game) {
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO, the
    /// choice the env's decline rule reads by its labels: two buttons, the first OPTIONS 0),
    /// through the constructor's own builder ([`intro_page`]). The ACCEPT and LEAVE pages have one
    /// button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Accept | CurScreen::Leave => ev_mut(g).dialog.add_option(1, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:32-36): a sound.

    /// `buttonEffect(buttonPressed)` (:39-74). The body texts, the rumble, the sound, the music
    /// and the FadeWipeParticle are display; the metrics are metrics.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                match button_pressed {
                    0 => {
                        Self::f_mut(g).screen = CurScreen::Accept;
                        ev_mut(g).dialog.update_option(0, 1, &[], false);
                    }
                    1 => {
                        Self::f_mut(g).screen = CurScreen::Leave;
                        ev_mut(g).dialog.update_option(0, 1, &[], false);
                    }
                    _ => {}
                }
                ev_mut(g).dialog.clear_remaining_options();
            }
            CurScreen::Accept => {
                // :57-67 the room COMPLETE; `nextRoom` a new node `(-1, 15)` holding a new
                // MonsterRoomBoss; `pathX.add(1)`, `pathY.add(15)`; the transition started (its
                // fade completes at the next pass, `abstract_dungeon::update_fading`).
                g.room.phase = RoomPhase::Complete;
                g.next_room = Some(map::BOSS_NODE);
                g.next_room_class = Some(RoomClass::MonsterRoomBoss);
                g.path_x.push(1);
                g.path_y.push(15);
                abstract_dungeon::next_room_transition_start(g);
            }
            CurScreen::Leave => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`SecretPortal()`, :27-28): take the portal (OPTIONS 0), leave (1).
/// [`SecretPortal::construct`]'s and [`SecretPortal::relabel`]'s.
fn intro_page(g: &mut Game) {
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[], false);
    d.add_option(1, &[], false);
}
