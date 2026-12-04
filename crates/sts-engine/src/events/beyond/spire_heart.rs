//! Java: com/megacrit/cardcrawl/events/beyond/SpireHeart.java — the VictoryRoom's event after the
//! Act-3 boss (`new VictoryRoom(EventType.HEART)`, `rooms::victory_room`). Its dialog runs only
//! when the run goes on into Act 4: with the final act on and the three keys held (`MIDDLE_2`'s
//! test, :158), its fourth click opens the door (`goToFinalAct`, :97-101:
//! `screens::door_unlock_screen`), whose exit builds TheEnding. Otherwise the run ends `VICTORY`
//! at the room's entry (protocol.md §6.3) and no click reaches it.
//!
//! **Not ported (display and profile):** the NPC and its animation, the fade colour and timer,
//! the screen shake, the slash effects (`BorderFlashEffect`, `DamageHeartEffect` on unseeded
//! `MathUtils` draws), the body texts, and the constructor's score and publisher statistics
//! (`GameOverScreen.calcScore`, the win streak, the leaderboard, the `DMG_DEALT` pref; :49-95).
//!
//! **Ported in full.** The class is in no event list: only the VictoryRoom builds it, through
//! `events::construct_event`. Its `DEATH` screen is unreachable by construction: the room builds
//! it only when the three keys open the door (`FinalAct::door_opens`, the same test as
//! `MIDDLE_2`'s), so `MIDDLE_2` always leads to `GO_TO_ENDING`; without the keys the run ends
//! `VICTORY` at the room's entry and no click reaches the dialog.

use crate::events::{EventClass, EventData, EventType, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::screens::door_unlock_screen;

/// `SpireHeart`.
pub struct SpireHeart;

/// The generated id the class registers under (`EventId::SpireHeart`).
pub const ID: EventId = EventId::SpireHeart;

crate::java_enum! {
    /// `SpireHeart.CUR_SCREEN` (:228-234).
    pub enum CurScreen {
        Intro = "INTRO",
        Middle = "MIDDLE",
        Middle2 = "MIDDLE_2",
        Death = "DEATH",
        GoToEnding = "GO_TO_ENDING",
    }
}

crate::java_fields! {
    /// J:events/beyond/SpireHeart.java:36 (the other fields are display and profile; module
    /// docs).
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for SpireHeart {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Room;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::SpireHeart(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `SpireHeart()` (:49-95): the body (text), `roomEventText.clear()`, one button (OPTIONS
    /// 0), `hasDialog = true`, `hasFocus = true`; the NPC, the score and the statistics are
    /// display and profile (module docs).
    fn construct(g: &mut Game) {
        let e = ev_mut(g);
        e.dialog.clear();
        e.dialog.add_option(0, &[], false);
        e.has_dialog = true;
        e.has_focus = true;
    }

    /// `buttonEffect(buttonPressed)` (:122-202), on the one button whatever its index.
    fn button_effect(g: &mut Game, _button_pressed: i32) {
        match Self::f(g).screen {
            // :125-129 the character's text; OPTIONS 1.
            CurScreen::Intro => {
                Self::f_mut(g).screen = CurScreen::Middle;
                ev_mut(g).dialog.update_option(0, 1, &[], false);
            }
            // :130-156 the damage text; OPTIONS 0; the slash effects (cosmetic, on unseeded
            // MathUtils draws).
            CurScreen::Middle => {
                Self::f_mut(g).screen = CurScreen::Middle2;
                ev_mut(g).dialog.update_option(0, 0, &[], false);
            }
            // :157-185 with the final act and the three keys the heart's animation and the door
            // text (OPTIONS 3), else the death text (OPTIONS 2).
            CurScreen::Middle2 => {
                if g.final_act.door_opens() {
                    // startHeartAnimation, the screen shake and rumble: display
                    Self::f_mut(g).screen = CurScreen::GoToEnding;
                    ev_mut(g).dialog.update_option(0, 3, &[], false);
                } else {
                    Self::f_mut(g).screen = CurScreen::Death;
                    ev_mut(g).dialog.update_option(0, 2, &[], false);
                }
            }
            // :186-192 the run's end shown as a death (`isDead`, the death screen as the victory
            // screen): unreachable by construction (module docs): the event exists only when the
            // door opens, so `MIDDLE_2` went to `GO_TO_ENDING`.
            CurScreen::Death => {
                crate::content_missing(
                    g,
                    "SpireHeart's DEATH click: the run ended VICTORY at the VictoryRoom's entry",
                );
            }
            // :193-198 the dialog cleared and hidden, focus dropped, then `goToFinalAct()`
            // (:97-101): `fadeColor.a = 0` (display), `screen = DOOR_UNLOCK`, the door opened in
            // its event version.
            CurScreen::GoToEnding => {
                let e = ev_mut(g);
                e.dialog.clear();
                e.has_focus = false;
                e.dialog.hide();
                door_unlock_screen::open(g, true);
            }
        }
    }
}
