//! Java: com/megacrit/cardcrawl/ui/panels/TopPanel.java — `update()` (:232-305) and
//! `destroyPotion(slot)` (:563-565). Of the top panel's update, the potion pop-up is logic, and
//! the deck and map buttons at a reward screen that shows neither Proceed nor the cancel button
//! (`updateDeckViewButtonLogic`, `updateMapButtonLogic`); gold, relic pages, the potion hover,
//! the settings button and those buttons' other uses are display and input.

use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CurrentScreen;
use crate::screens::dungeon_map_screen;
use crate::ui::{cancel_button, overlay_menu, potion_pop_up, proceed_button};

/// `update()` (:232-305): unless the screen is UNLOCK or NO_INTERACT, `potionUi.update()`
/// (:241) consumes a potion input (DESIGN §4.3: the first logic of the pass); then, unless it
/// is NO_INTERACT or DOOR_UNLOCK, the buttons (`updateButtons`, :280; :567-574, in Java's
/// order: settings, deck, map): the deck button's click ([`update_deck_view_button_logic`]) and
/// the map button's ([`update_map_button_logic`]).
pub fn update(g: &mut Game) {
    // `AbstractDungeon.screen != null`: the engine's screen is never null.
    if g.ui.screen != CurrentScreen::Unlock && g.ui.screen != CurrentScreen::NoInteract {
        // relic offsets, updateGold, updatePotions (hover, opening the pop-up: the input the
        // oracle injects), updateRelics: display and input
        potion_pop_up::update(g);
        // controller mode: not modelled
    }
    // :267-304 mod hitboxes, hp/gold hover, the settings and deck buttons: input and display
    if g.ui.screen != CurrentScreen::NoInteract && g.ui.screen != CurrentScreen::DoorUnlock {
        update_deck_view_button_logic(g);
        update_map_button_logic(g);
    }
}

/// `updateDeckViewButtonLogic()` (:700-796), for the one click the engine models: the deck
/// button at COMBAT_REWARD (`Ui::deck_button_clicked`, the `skip` of a reward screen showing
/// neither Proceed nor the cancel button, `combat_reward_screen::legal`). The button is enabled
/// at COMBAT_REWARD (:714-731) and the card pop-up is closed, so (:735-739)
/// `closeCurrentScreen()`, `deckViewScreen.open()` and `previousScreen = COMBAT_REWARD`. The
/// input is the round trip: the deck view's "Return" (the overlay cancel button `open` shows) is
/// clicked too and consumed by this pass's overlay stage (`CancelButton.update` →
/// `closeCurrentScreen()`: the MASTER_DECK_VIEW case, then `openPreviousScreen(COMBAT_REWARD)` →
/// `combatRewardScreen.reopen()`, which shows the labelled screen's cancel button again,
/// J:dungeons/AbstractDungeon.java:2463-2471, 2561-2574; J:screens/CombatRewardScreen.java:
/// 245-254). Under MASTER_DECK_VIEW only `deckViewScreen.update()` runs (display), so nothing
/// else changes in between, as in the oracle's frames.
fn update_deck_view_button_logic(g: &mut Game) {
    if !std::mem::take(&mut g.ui.deck_button_clicked) {
        return;
    }
    debug_assert_eq!(g.ui.screen, CurrentScreen::CombatReward);
    abstract_dungeon::close_current_screen(g);
    master_deck_view_open(g);
    g.ui.previous_screen = Some(CurrentScreen::CombatReward);
    // InputHelper.justClickedLeft = false: input. The deck view's "Return":
    g.ui.cancel_button.clicked = true;
}

/// `MasterDeckViewScreen.open()` (J:screens/MasterDeckViewScreen.java:183-203): `releaseCard()`,
/// the sound, scroll and card display state, the banner hidden (display), `isScreenUp = true`,
/// `screen = MASTER_DECK_VIEW`, Proceed hidden, the combat panels hidden, the black screen
/// (display), the overlay cancel button shown ("Return").
fn master_deck_view_open(g: &mut Game) {
    abstract_player::release_card(g);
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::MasterDeckView;
    proceed_button::hide(g);
    overlay_menu::hide_combat_panels(g);
    cancel_button::show(g);
}

/// `updateMapButtonLogic()` (:797-900), for the one click the engine models: the map button at
/// COMBAT_REWARD (`Ui::map_button_clicked`, the `confirm` of a reward screen showing neither
/// Proceed nor the cancel button, `combat_reward_screen::legal`). The button is enabled at
/// COMBAT_REWARD (:807-825) and the card pop-up is closed. A `FadeWipeParticle` in
/// `topLevelEffects` would swallow the click (:829-833), but none is live at such a decision:
/// one is added only by a map click, every time on the first room's (J:map/MapRoomNode.java:306)
/// and on the others without FAST_MODE (:258-260), and it is gone about 2 s later, before any
/// reward screen of a later room. So (:839-842) `closeCurrentScreen()`,
/// `dungeonMapScreen.open(false)`, `previousScreen = COMBAT_REWARD`: the same three calls as
/// Proceed's on the reward screen of a plain room (J:ui/buttons/ProceedButton.java:173-175; in a
/// boss room Proceed goes to the treasure room, in most event rooms it only closes the screen).
fn update_map_button_logic(g: &mut Game) {
    if !std::mem::take(&mut g.ui.map_button_clicked) {
        return;
    }
    debug_assert_eq!(g.ui.screen, CurrentScreen::CombatReward);
    abstract_dungeon::close_current_screen(g);
    dungeon_map_screen::open(g, false);
    g.ui.previous_screen = Some(CurrentScreen::CombatReward);
    // InputHelper.justClickedLeft = false: input
}

/// `destroyPotion(slot)` (:563-565): `player.potions.set(slot, new PotionSlot(slot))`.
pub fn destroy_potion(g: &mut Game, slot: usize) {
    g.player.potions[slot] = None;
}
