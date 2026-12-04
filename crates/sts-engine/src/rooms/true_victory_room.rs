//! Java: com/megacrit/cardcrawl/rooms/TrueVictoryRoom.java — the run's end after the Heart
//! (Act 4, behind the final act): TheEnding's boss room's Proceed builds `new TrueVictoryRoom()`
//! at `(3, 4)` (`ProceedButton.goToTrueVictoryRoom`, J:ui/buttons/ProceedButton.java:208-216);
//! the constructor is `Room::true_victory_room` (its `proceedButton.hideInstantly()` runs where the
//! room object is built: `ui::proceed_button`, `dungeons::the_ending`). The episode ends at its
//! entry ([`Outcome::Victory`], protocol.md §6.3), as at the Act-3 VictoryRoom's without the
//! keys, so `update` (:25-29: the cutscene, display) never runs.

use crate::game::{Game, Outcome};
use crate::generated::enums::CurrentScreen;
use crate::ui::proceed_button;

/// `onPlayerEntry()` (:17-23): `isScreenUp = true`, Proceed hidden, the cursor hidden (display),
/// `screen = NO_INTERACT`.
///
/// Not Java: the run's end, the outcome set here (the oracle reports `VICTORY` at the first
/// boundary inside this room), so the pass that entered the room is the last.
pub fn on_player_entry(g: &mut Game) {
    g.ui.is_screen_up = true;
    proceed_button::hide(g);
    // GameCursor.hidden = true: display
    g.ui.screen = CurrentScreen::NoInteract;
    if g.outcome.is_none() {
        g.outcome = Some(Outcome::Victory);
    }
}
