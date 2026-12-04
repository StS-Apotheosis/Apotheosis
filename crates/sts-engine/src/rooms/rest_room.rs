//! Java: com/megacrit/cardcrawl/rooms/RestRoom.java — the rest site: the constructor is
//! `Room::rest_room`; `onPlayerEntry` builds the `CampfireUI` and runs the relics'
//! `onEnterRestRoom`; `update` runs the campfire. The fire sound (`fireSoundId`, `cutFireSound`,
//! `fadeIn`, `updateAmbience`) and the music are audio; `getCardRarity` is the rewards' (track C).

use crate::game::Game;
use crate::relics;
use crate::rooms::abstract_room;
use crate::rooms::campfire_ui::{self, CampfireUi};

/// `onPlayerEntry()` (:22-34): the campfire UI, then every relic's `onEnterRestRoom()`.
pub fn on_player_entry(g: &mut Game) {
    // music.silenceBGM, the fire sound: audio
    let ui = CampfireUi::new(g);
    g.room.campfire = Some(ui);
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::on_enter_rest_room(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}

/// `update()` (:42-47): `super.update()`, then the campfire UI's.
pub fn update(g: &mut Game) {
    abstract_room::update(g);
    if g.room.campfire.is_some() {
        campfire_ui::update(g);
    }
}
