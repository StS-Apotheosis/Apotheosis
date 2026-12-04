//! Java: com/megacrit/cardcrawl/rooms/EmptyRoom.java — Neow's node when `NEOW_SKIP` is off (the
//! pinned profile has it on, J:dungeons/Exordium.java:54-63). The constructor is
//! `Room::empty_room`; `onPlayerEntry` (:8-9) does nothing.

use crate::game::Game;

/// `onPlayerEntry()` (:8-9): empty.
pub fn on_player_entry(_g: &mut Game) {}
