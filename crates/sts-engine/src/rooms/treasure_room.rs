//! Java: com/megacrit/cardcrawl/rooms/TreasureRoom.java — the treasure room: the constructor is
//! `Room::treasure_room`; `onPlayerEntry` rolls the chest (`getRandomChest`, treasureRng);
//! `update` runs the chest (its click). The shine effects (`updateShiny`), the music and the
//! Proceed label are display.

use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::rewards::chests;
use crate::rooms::abstract_room;

/// `onPlayerEntry()` (:27-32): `chest = AbstractDungeon.getRandomChest()`.
pub fn on_player_entry(g: &mut Game) {
    // playBGM(null): audio
    let chest = abstract_dungeon::get_random_chest(g);
    g.room.chest = Some(chest);
    // proceedButton.setLabel(TEXT[0]): text
}

/// `update()` (:35-42): `super.update()`, then `chest.update()`; `updateShiny()` is display.
pub fn update(g: &mut Game) {
    abstract_room::update(g);
    if g.room.chest.is_some() {
        chests::update(g);
    }
}
