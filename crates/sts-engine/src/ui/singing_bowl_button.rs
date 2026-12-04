//! Java: com/megacrit/cardcrawl/ui/buttons/SingingBowlButton.java — the card reward screen's
//! "+2 Max HP" option while Singing Bowl is held: `isHidden` (shown by `show(rItem)` from the
//! screen's `open` and `reopen`, hidden by `hide()`), the click (`update()`, :42-71) and
//! `onClick()` (:73-78). The position, colours, text and sound are display. The button's state
//! lives in [`crate::screens::card_reward_screen::CardRewardScreen`] (`bowl_hidden`; its `rItem`
//! is the screen's).

use crate::creature::{self, Creature};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::screens::card_reward_screen;

/// The click branch of `update()` (:53-59): `onClick()`, `cardRewardScreen.closeFromBowlButton()`
/// (metrics), `closeCurrentScreen()`, `hide()`.
pub fn click(g: &mut Game) {
    // CInputActionSet.proceed.unpress(), hb.clicked = false: input
    on_click(g);
    card_reward_screen::close_from_bowl_button(g);
    abstract_dungeon::close_current_screen(g);
    g.ui.card_reward.bowl_hidden = true;
}

/// `onClick()` (:73-78): `getRelic("Singing Bowl").flash()` and the sound (display),
/// `player.increaseMaxHp(2, true)`, then the card reward item leaves the combat reward screen
/// (`combatRewardScreen.rewards.remove(this.rItem)`: `rItem` is the item the screen was opened
/// from, non-null whenever the button is shown).
pub fn on_click(g: &mut Game) {
    creature::increase_max_hp(g, Creature::Player, 2, true);
    if let Some(idx) = g.ui.card_reward.r_item
        && idx < g.ui.combat_reward.rewards.len()
    {
        g.ui.combat_reward.rewards.remove(idx);
    }
}
