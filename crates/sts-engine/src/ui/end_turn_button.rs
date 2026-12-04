//! Java: com/megacrit/cardcrawl/ui/buttons/EndTurnButton.java — `enable()`, `disable()`,
//! `disable(isEnemyTurn)` (:164-189). The rest of the class is input and display.

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::new_queue_card_action::NewQueueCardAction;
use crate::characters::abstract_player;
use crate::game::Game;

/// `enable()` (:164-167).
pub fn enable(g: &mut Game) {
    g.ui.end_turn_enabled = true;
}

/// `disable(isEnemyTurn)` (:169-183): the END_TURN input's path (DESIGN §4.5).
pub fn disable_turn(g: &mut Game, is_enemy_turn: bool) {
    // InputHelper.moveCursorToNeutralPosition: input
    add_to_bottom(g, Action::NewQueueCard(NewQueueCardAction::end_turn()));
    g.ui.end_turn_enabled = false;
    // hb.hovered, isGlowing: display
    if is_enemy_turn {
        // label, sound: display
        g.player.end_turn_queued = true;
        abstract_player::release_card(g);
    }
}

/// `disable()` (:185-189).
pub fn disable(g: &mut Game) {
    g.ui.end_turn_enabled = false;
}
