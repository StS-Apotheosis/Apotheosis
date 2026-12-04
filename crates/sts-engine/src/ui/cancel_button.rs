//! Java: com/megacrit/cardcrawl/ui/buttons/CancelButton.java — the overlay cancel button
//! (`overlayMenu.cancelButton`): shown by the upgrade, transform and purge grids, the shop and
//! the map ("Return"); its click (`update`, :46-114, in the overlay stage) cancels the grid's
//! confirm step, closes a deck grid back to the campfire, or closes the current screen. The
//! glow, slide and hover are display; the character-select branches are the main menu's.

use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CurrentScreen;
use crate::rooms::RoomClass;
use crate::screens::grid_select_screen;

/// The button's logic state: `isHidden` (:32) and the pending click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CancelButton {
    /// `isHidden` (:32): `skip` on a grid is legal exactly when it is false.
    pub hidden: bool,
    /// Not Java: `hb.clicked`, injected at the current decision and consumed by [`update`] in
    /// the next pass's overlay stage.
    pub clicked: bool,
}

impl Default for CancelButton {
    fn default() -> Self {
        CancelButton {
            hidden: true,
            clicked: false,
        }
    }
}

/// `show(buttonText)` (:163-176): `isHidden = false` (the text and slide are display).
pub fn show(g: &mut Game) {
    g.ui.cancel_button.hidden = false;
}

/// `hide()` (:144-151): `isHidden = true` when shown (`justClickedLeft = false`: input).
pub fn hide(g: &mut Game) {
    g.ui.cancel_button.hidden = true;
}

/// `hideInstantly()` (:153-161): as `hide()` without the slide.
pub fn hide_instantly(g: &mut Game) {
    g.ui.cancel_button.hidden = true;
}

/// `update()` (:46-114) on the pass's click, while shown: `screenSwap = false`, the button
/// hidden, then by screen: a deck grid (`forUpgrade || forTransform || forPurge`) either closes
/// (and reopens the campfire UI in a rest room) or cancels its confirm step
/// (`gridSelectScreen.cancelUpgrade()`); any other screen closes (in the boss treasure room's
/// BOSS_REWARD, the chest closes first; that screen's own cancel is `MenuCancelButton`, so this
/// branch is reached only through the overlay button).
pub fn update(g: &mut Game) {
    if g.ui.cancel_button.hidden {
        g.ui.cancel_button.clicked = false;
        return;
    }
    // updateGlow, hb.update, hover sounds: display
    if !std::mem::take(&mut g.ui.cancel_button.clicked) {
        return;
    }
    g.ui.screen_swap = false;
    // InputHelper.pressedEscape = false: input
    hide(g);
    // CardCrawlGame.mode == CHAR_SELECT: the main menu
    // screen == MAP: a sound
    let grid = &g.ui.grid;
    if g.ui.screen == CurrentScreen::Grid
        && (grid.for_upgrade || grid.for_transform || grid.for_purge)
    {
        if !g.ui.grid.confirm_screen_up {
            abstract_dungeon::close_current_screen(g);
            if g.room.class == RoomClass::RestRoom
                && let Some(c) = g.room.campfire.as_mut()
            {
                c.reopen();
            }
            return;
        }
        grid_select_screen::cancel_upgrade(g);
    } else {
        if g.room.class == RoomClass::TreasureRoomBoss && g.ui.screen == CurrentScreen::BossReward {
            crate::rewards::chests::close(g);
        }
        abstract_dungeon::close_current_screen(g);
    }
}
