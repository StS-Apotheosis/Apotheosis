//! Java: com/megacrit/cardcrawl/ui/ and core/OverlayMenu.java — the UI objects whose state is
//! game logic (the end-turn button's `enabled`, `EnergyPanel.totalCount`, the Proceed and cancel
//! buttons' `isHidden`) and the screen state.

pub mod campfire;
pub mod cancel_button;
pub mod end_turn_button;
pub mod energy_panel;
pub mod overlay_menu;
pub mod potion_pop_up;
pub mod proceed_button;
pub mod singing_bowl_button;
pub mod top_panel;

use crate::generated::enums::CurrentScreen;
use crate::screens::boss_relic_select_screen::BossRelicSelectScreen;
use crate::screens::card_reward_screen::CardRewardScreen;
use crate::screens::combat_reward_screen::CombatRewardScreen;
use crate::screens::door_unlock_screen::DoorUnlockScreen;
use crate::screens::dungeon_map_screen::DungeonMapScreen;
use crate::screens::grid_select_screen::GridSelectScreen;
use crate::screens::hand_card_select_screen::HandCardSelectScreen;
use crate::shop::shop_screen::ShopScreen;
use cancel_button::CancelButton;
use potion_pop_up::PotionPopUp;
use proceed_button::ProceedButton;

/// `AbstractDungeon.screen`, `previousScreen`, `isScreenUp`, `screenSwap`, the end-turn button
/// and the select and reward screens' state.
#[derive(Clone, Debug, PartialEq)]
pub struct Ui {
    pub screen: CurrentScreen,
    pub previous_screen: Option<CurrentScreen>,
    pub is_screen_up: bool,
    /// `AbstractDungeon.screenSwap` (J:dungeons/AbstractDungeon.java:221), read by
    /// `closeCurrentScreen` (DESIGN §4.10). **Not dumped:** canonical `ui` format 1 has no such
    /// field, and it is false at every M1 decision (nothing sets it before the M3 screens).
    pub screen_swap: bool,
    /// `overlayMenu.endTurnButton.enabled` (J:ui/buttons/EndTurnButton.java:46).
    pub end_turn_enabled: bool,
    /// `AbstractDungeon.handCardSelectScreen`.
    pub hand_select: HandCardSelectScreen,
    /// `AbstractDungeon.gridSelectScreen`.
    pub grid: GridSelectScreen,
    pub card_reward: CardRewardScreen,
    pub combat_reward: CombatRewardScreen,
    /// `AbstractDungeon.bossRelicScreen`.
    pub boss_relic: BossRelicSelectScreen,
    /// `AbstractDungeon.dungeonMapScreen` (the pending node click).
    pub map_screen: DungeonMapScreen,
    /// `AbstractDungeon.shopScreen` (the stock, prices, the purge; the pending click).
    pub shop_screen: ShopScreen,
    /// `overlayMenu.proceedButton`.
    pub proceed: ProceedButton,
    /// `overlayMenu.cancelButton` (the grids' and the map's "Return").
    pub cancel_button: CancelButton,
    /// `topPanel.potionUi`: the pending potion input.
    pub potion_pop_up: PotionPopUp,
    /// `CardCrawlGame.mainMenuScreen.doorUnlockScreen` (J:screens/mainMenu/MainMenuScreen.java:
    /// 76): the door to Act 4 ([`DoorUnlockScreen`]; not dumped).
    pub door_unlock: DoorUnlockScreen,
    /// Not Java: the top panel's map button (`topPanel.mapHb`) clicked at the current decision,
    /// consumed by `top_panel::update` in the next pass. Offered only as the `confirm` of a
    /// COMBAT_REWARD that shows neither Proceed nor the cancel button
    /// (`combat_reward_screen::legal`). Not dumped (an input, like `proceed.clicked`).
    pub map_button_clicked: bool,
    /// Not Java: the top panel's deck button (`topPanel.deckHb`) clicked at the current decision,
    /// consumed by `top_panel::update` in the next pass, whose deck view the overlay stage's
    /// cancel button ("Return") closes in the same pass. Offered only as the `skip` of a
    /// COMBAT_REWARD that shows neither Proceed nor the cancel button
    /// (`combat_reward_screen::legal`). Not dumped (an input, like `proceed.clicked`).
    pub deck_button_clicked: bool,
    /// Not Java: how many times `hand.refreshHandLayout()` ran this episode (wrapping). A
    /// diagnostic the screens golden compares (`tests/it/screens.rs`: `showCombatPanels` is the
    /// only logic of `closeCurrentScreen`'s overlay calls); game logic never reads it, and it is
    /// never dumped or compared.
    pub refresh_hand_layout_calls: u32,
}

impl Default for Ui {
    fn default() -> Self {
        Ui {
            screen: CurrentScreen::None,
            previous_screen: None,
            is_screen_up: false,
            screen_swap: false,
            end_turn_enabled: false,
            hand_select: HandCardSelectScreen::default(),
            grid: GridSelectScreen::default(),
            card_reward: CardRewardScreen::default(),
            combat_reward: CombatRewardScreen::default(),
            boss_relic: BossRelicSelectScreen::default(),
            map_screen: DungeonMapScreen::default(),
            shop_screen: ShopScreen::default(),
            proceed: ProceedButton::default(),
            cancel_button: CancelButton::default(),
            potion_pop_up: PotionPopUp::default(),
            door_unlock: DoorUnlockScreen::default(),
            map_button_clicked: false,
            deck_button_clicked: false,
            refresh_hand_layout_calls: 0,
        }
    }
}
