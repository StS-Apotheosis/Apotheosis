//! Java: com/megacrit/cardcrawl/screens/DoorUnlockScreen.java — the door to Act 4
//! (`CardCrawlGame.mainMenuScreen.doorUnlockScreen`), opened in its event version by SpireHeart's
//! last click (`goToFinalAct`, J:events/beyond/SpireHeart.java:97-101) and updated by the dungeon's
//! screen stage while `screen == DOOR_UNLOCK` (J:dungeons/AbstractDungeon.java:2233-2235, with no
//! `room.update()`).
//!
//! **A sequential gate (R-GATE, DESIGN §4.8):** in its event version the screen takes no input:
//! the fade, the locks' light-up, the circle's turn and the door's opening run on their own
//! timers (FAST_MODE: 1 + 1 + 1 + 2 s and the 0.01 s auto-continue, :76-82, 101-137, 159-263),
//! then `exit()` (:139-157) ends it. Nothing else changes game state in those frames (the
//! screen stage runs no room update, the effects are cosmetic, no input reaches a button), so the
//! engine runs `exit()` at the screen's first update. The locks, the particles (unseeded
//! `MathUtils`), the sounds and the shakes are display.

use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::{CurrentScreen, RoomPhase};

/// The door's state the engine keeps (not dumped: the main menu's screen object).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DoorUnlockScreen {
    /// `eventVersion` (:44).
    pub event_version: bool,
    /// Not Java: `exit()` ran for this opening (its timers are spent: later updates do nothing).
    pub exited: bool,
}

/// `open(eventVersion)` (:53-99) with the caller's `screen = DOOR_UNLOCK` (SpireHeart's
/// `goToFinalAct`): the locks, the timers (FAST_MODE's), the cursor and the music are display and
/// the gate ([`update`]).
pub fn open(g: &mut Game, event_version: bool) {
    g.ui.screen = CurrentScreen::DoorUnlock;
    g.ui.door_unlock = DoorUnlockScreen {
        event_version,
        exited: false,
    };
}

/// `update()` (:101-110), the gate collapsed (module docs): `exit()` once.
pub fn update(g: &mut Game) {
    if g.ui.door_unlock.exited {
        return;
    }
    g.ui.door_unlock.exited = true;
    exit(g);
}

/// `exit()` (:139-157): the locks disposed (display); in the event version `mode = GAMEPLAY`
/// (already), `CardCrawlGame.nextDungeon = "TheEnding"` (the room the door stands in is the
/// VictoryRoom: `dungeons::next_dungeon` builds TheEnding from it), the music faded (audio), the
/// room COMPLETE, `fadeOut()` and `isDungeonBeaten = true`: the next pass's fading stage completes
/// the fade and the act transition follows, as after a boss chest's Proceed. The main-menu
/// version (the credits') is out of scope.
fn exit(g: &mut Game) {
    if !g.ui.door_unlock.event_version {
        crate::content_missing(
            g,
            "DoorUnlockScreen.exit outside its event version (the menu's)",
        );
        return;
    }
    g.room.phase = RoomPhase::Complete;
    abstract_dungeon::fade_out(g);
    g.is_dungeon_beaten = true;
}
