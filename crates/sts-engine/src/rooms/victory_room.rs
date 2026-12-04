//! Java: com/megacrit/cardcrawl/rooms/VictoryRoom.java — the run's end (M5), or with the final
//! act the door to Act 4. The Act-3 boss room's Proceed builds `new VictoryRoom(EventType.HEART)`
//! at `(-1, 15)` (`ProceedButton.goToVictoryRoomOrTheDoor`, J:ui/buttons/ProceedButton.java:
//! 218-227); the constructor is `Room::victory_room`. Without the final act and the three keys
//! the episode ends at its entry ([`Outcome::Victory`], protocol.md §6.3), so `update` never runs;
//! with them the room's SpireHeart (`events::beyond::spire_heart`) takes four clicks and opens
//! the door, whose exit builds TheEnding (`dungeons::next_dungeon`).

use crate::events;
use crate::game::{Game, Outcome};
use crate::generated::ids::EventId;
use crate::rooms::abstract_room;
use crate::ui::proceed_button;

/// `onPlayerEntry()` (:15-24): Proceed hidden; the HEART type builds a `SpireHeart` event and
/// calls its `onEnterRoom()` (the base's, empty).
///
/// Not Java: without the final act and the three keys (`FinalAct::door_opens`, SpireHeart's own
/// test at its third click, J:events/beyond/SpireHeart.java:158) the run ends here: the outcome is
/// set (as `Outcome::ActEnd` is at the act transition's start), so the pass that entered the room
/// is the last, and SpireHeart is not built (its constructor's work is display, the score screen
/// and the profile's statistics, J:events/beyond/SpireHeart.java:49-95; its three clicks end in
/// the death screen as the victory screen, :122-192, which no input reaches: the oracle reports
/// `VICTORY` at the first boundary inside this room, before them). Canonical state dumps a room's
/// event only in an `EventRoom` or `NeowRoom` (canonical_state.md §6).
pub fn on_player_entry(g: &mut Game) {
    proceed_button::hide(g);
    // :18-22 case HEART: event = new SpireHeart(); event.onEnterRoom().
    if g.final_act.door_opens() {
        events::construct_event(g, EventId::SpireHeart);
        events::on_enter_room(g);
    } else if g.outcome.is_none() {
        g.outcome = Some(Outcome::Victory);
    }
}

/// `update()` (:26-32): `super.update()` (the EVENT phase polls the dialog, J:rooms/
/// AbstractRoom.java:220-222), then the event's `update()` while no screen is up. Unlike an
/// EventRoom the room never completes on its own: the door's exit sets COMPLETE.
pub fn update(g: &mut Game) {
    abstract_room::update(g);
    if g.room.event.is_some() && !g.ui.is_screen_up {
        events::update(g);
    }
}
