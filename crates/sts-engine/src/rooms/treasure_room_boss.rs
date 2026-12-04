//! Java: com/megacrit/cardcrawl/rooms/TreasureRoomBoss.java — the boss treasure room: the
//! constructor is `Room::treasure_room_boss` (it names the next dungeon, `TheCity`, where the
//! episode ends: `Outcome::ActEnd`); `onPlayerEntry` builds the `BossChest` (three boss relics);
//! `update` runs the chest. The music, the Proceed label and the shine effects are display.

use crate::game::Game;
use crate::rewards::chests::{self, Chest};
use crate::rooms::abstract_room;

/// `onPlayerEntry()` (:55-63): `chest = new BossChest()` (the "Blight Chests" custom mod is
/// off: the Proceed label is set, text).
pub fn on_player_entry(g: &mut Game) {
    // music.silenceBGM, playBGM("SHRINE"): audio
    let chest = Chest::boss(g);
    g.room.chest = Some(chest);
}

/// `update()` (:66-70): `super.update()`, `chest.update()`; `updateShiny()` is display.
pub fn update(g: &mut Game) {
    abstract_room::update(g);
    chests::update(g);
}
