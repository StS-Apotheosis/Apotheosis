//! Java: com/megacrit/cardcrawl/core/OverlayMenu.java — `update()` (:45-82: the overlay stage of
//! a pass, DESIGN §4.3), `showCombatPanels()` and `hideCombatPanels()` (:92-119). Of the panels'
//! updates only the Proceed and cancel buttons' clicks and the relics' `update()` (R-RELIC's
//! fly-in completion, the relic polls) are logic; positions and the black screen are display.

use crate::cards::card_group;
use crate::game::Game;
use crate::relics;
use crate::ui::{cancel_button, proceed_button};

/// `update()` (:45-82): the panels (display), `endTurnButton.update()` (display: `enabled` is
/// written elsewhere), `proceedButton.update()`, `cancelButton.update()`, the black screen, then
/// `player.relics[i].update()` in order (the `obtain()` path's fly-in completes here, R-RELIC,
/// DESIGN §4.9; then the class's poll: Astrolabe, the Bottled relics, Calling Bell, Dolly's Mirror,
/// Empty Cage, Pandora's Box), then
/// `relicQueue` (`spawnRelicAndObtain`: track C's path; nothing queues into it yet).
pub fn update(g: &mut Game) {
    proceed_button::update(g);
    cancel_button::update(g);
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::update(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    // blights: none for the Ironclad; relicQueue: empty (no caller in scope yet)
}

/// `new OverlayMenu(p)` (:25-43), as every dungeon constructor builds one
/// (J:dungeons/AbstractDungeon.java:253, 297): new panels (display), a new `EndTurnButton`
/// (`enabled = false`, J:ui/buttons/EndTurnButton.java:59-66), a new `ProceedButton` (hidden,
/// `callingBellCheck` set) and a new `CancelButton` (hidden). `relicQueue` is empty and
/// `combatPanelsShown` display.
pub fn new_overlay_menu(g: &mut Game) {
    g.ui.end_turn_enabled = false;
    g.ui.proceed = crate::ui::proceed_button::ProceedButton::default();
    g.ui.cancel_button = crate::ui::cancel_button::CancelButton::default();
}

/// `showCombatPanels()` (:92-105): the panels shown (display), `proceedButton.hide()` while no
/// tip is up (`ftue == null`: the pinned profile has every tip seen), then
/// `hand.refreshHandLayout()`.
pub fn show_combat_panels(g: &mut Game) {
    // combatPanelsShown, panels' show(): display
    proceed_button::hide(g);
    card_group::refresh_hand_layout(g);
}

/// `hideCombatPanels()` (:107-119): display only.
pub fn hide_combat_panels(_g: &mut Game) {}
