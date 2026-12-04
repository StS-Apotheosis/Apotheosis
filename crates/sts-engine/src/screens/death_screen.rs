//! Java: com/megacrit/cardcrawl/screens/DeathScreen.java — the constructor,
//! which `AbstractPlayer.damage` runs when the player dies (J:characters/AbstractPlayer.java:1725),
//! and `reopen()`, which `openPreviousScreen(DEATH)` runs. The constructor's state writes
//! (:79-83) put the dungeon under the DEATH screen, which stops the combat stage
//! (`room.update()` is not called for DEATH) and the inner loop (`isScreenUp`).

use crate::game::Game;
use crate::generated::enums::CurrentScreen;

/// `new DeathScreen(monsters)` (:60-83): `getCurrRoom().clearEvent()` (J:rooms/AbstractRoom.java:
/// 738-743: the room's event, if any, clears both its dialogs: `GenericEventDialog.clear()` hides
/// it and drops its buttons, `RoomEventDialog.clear()` drops the static button list; a player
/// killed by an event's damage, Golden Idol's or the Mushrooms' fight, leaves a dialog with no
/// button), then `screen = DEATH`, `previousScreen = null`, `isScreenUp = true`. Score checks,
/// banners, music and metrics are not game state here.
pub fn open(g: &mut Game) {
    if let Some(e) = g.room.event.as_deref_mut() {
        // imageEventText.clear(); roomEventText.clear(): the event uses one of the two, the
        // other is empty (`EventDialog`).
        e.dialog.clear();
    }
    g.ui.screen = CurrentScreen::Death;
    g.ui.previous_screen = None;
    g.ui.is_screen_up = true;
}

/// `reopen()` → `reopen(false)` (:384-417): `previousScreen = DEATH`. The stats timer, banner,
/// black screen and return button are display.
pub fn reopen(g: &mut Game) {
    g.ui.previous_screen = Some(CurrentScreen::Death);
}
