//! Java: com/megacrit/cardcrawl/rooms/EventRoom.java — the `?` room: `onPlayerEntry` picks the
//! event on a throw-away duplicate of `eventRng` and `update` runs the event beside the room's
//! own update; the room completes when the event lets go (R-GATE: no timer, the event's
//! `waitTimer` is the dialog's first show). `NeowRoom.update` is identical (J:neow/NeowRoom.java:
//! 20-29) and shares [`update`].

use crate::events;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::rng::StsRandom;
use crate::rooms::abstract_room;
use crate::ui::proceed_button;

/// `onPlayerEntry()` (:17-22): `proceedButton.hide()` (display), then the event is generated on
/// `new Random(Settings.seed, eventRng.counter)`, a duplicate whose draws are thrown away
/// (`eventRng` itself does not move; traces.md §3.3 labels the duplicate
/// `eventDup@EventRoom.onPlayerEntry`), and `onEnterRoom()`.
pub fn on_player_entry(g: &mut Game) {
    proceed_button::hide(g);
    crate::world::mark(g, crate::world::WorldRead::Seed); // not Java: crate::world (the seed read)
    // (Under the RNG Fix mod this duplicate has a seed of its own: crate::rng::fix.)
    let dup_seed = if crate::rng::fix::enabled() {
        crate::rng::fix::event_pick_seed(g.seed)
    } else {
        g.seed
    };
    let mut dup = StsRandom::with_counter(dup_seed, g.rng.event.counter);
    events::generate_event(g, &mut dup);
    events::on_enter_room(g);
}

/// `update()` (:26-35): `super.update()` (the EVENT phase runs the dialog, J:rooms/
/// AbstractRoom.java:220-222), then the event's `update()` unless a screen is up, then the
/// completion: `waitTimer == 0 && !hasFocus && phase != COMBAT` → `phase = COMPLETE`,
/// `event.reopen()`.
pub fn update(g: &mut Game) {
    abstract_room::update(g);
    if g.room.event.is_none() {
        // A room whose event the content gate refused (`events::generate_event` stopped the
        // episode): nothing to run.
        return;
    }
    if !g.ui.is_screen_up {
        events::update(g);
    }
    let ev = g.room.event.as_ref().expect("checked above");
    if ev.wait_timer_zero() && !ev.has_focus && g.room.phase != RoomPhase::Combat {
        g.room.phase = RoomPhase::Complete;
        events::reopen(g);
    }
}
