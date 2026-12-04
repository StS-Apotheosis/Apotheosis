//! Java: com/megacrit/cardcrawl/neow/NeowRoom.java — the run's first room: `phase = EVENT`,
//! `event = new NeowEvent(isDone)`, `event.onEnterRoom()` in the constructor (:8-12);
//! `onPlayerEntry` only hides the Proceed button (:15-17); `update` is `EventRoom`'s (:20-29,
//! [`crate::rooms::event_room::update`]).

use crate::events;
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::rooms::{Room, RoomClass};

/// `new NeowRoom(isDone)` (:8-12) as the current room: `phase = EVENT`, the NeowEvent built
/// (`events::make_event`) and its `onEnterRoom()`. `isDone` is true only on a loaded save
/// (J:core/CardCrawlGame.java), so the engine builds the `false` event (track D's
/// `NeowEvent::construct`).
pub fn enter(g: &mut Game) {
    g.room = Room::neow_room();
    neow_event_in(g);
}

/// The constructor's tail (:10-11): `this.event = new NeowEvent(isDone); this.event.onEnterRoom()`
/// on the current (Neow) room; track A's `Game::new_run` calls it where the comment sits.
pub fn neow_event_in(g: &mut Game) {
    debug_assert_eq!(g.room.class, RoomClass::NeowRoom);
    events::make_event(g, EventId::Neow);
    events::on_enter_room(g);
}

/// `onPlayerEntry()` (:15-17): `proceedButton.hide()`.
pub fn on_player_entry(g: &mut Game) {
    crate::ui::proceed_button::hide(g);
}
