//! Java: com/megacrit/cardcrawl/ui/panels/PotionPopUp.java — the potion pop-up's logic: the use
//! and discard paths of `updateInput()` (:241-305) and `updateTargetMode()` (:196-239), which
//! `update()` (:62-78) runs. Hitboxes, hover colours, the controller and the tips are display and
//! input.
//!
//! **Inputs** (protocol.md §7.2): the oracle opens the pop-up on a slot and clicks its top
//! ("use"/"throw") or bottom ("discard") hitbox; a targeted potion enters target mode on that
//! frame and is thrown at the hovered monster on a later one. The engine stores the agent's input
//! as a [`PotionClick`] and runs the path here, at the top-panel stage of the next pass (DESIGN
//! §4.3). A decision is idle, so the frames between the open and the target click change nothing,
//! and both halves of the targeted path run in that one pass.

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::hand_check_action::HandCheckAction;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PowerId;
use crate::potions;
use crate::relics;
use crate::ui::top_panel;

/// The agent's click on the pop-up, pending until the next pass's top-panel stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PotionClick {
    /// "Use"/"throw" on the potion in `slot`, at monster `target` (its index in
    /// `room.monsters.monsters`) when the potion requires a target.
    Use { slot: usize, target: Option<usize> },
    /// "Discard" on the potion in `slot`.
    Discard { slot: usize },
}

/// The pop-up's state that carries logic: the pending click (the rest of `PotionPopUp`, its
/// `slot`, `potion`, `isHidden` and `targetMode`, is closed again at every decision).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PotionPopUp {
    /// Not dumped: `None` at every decision (a pending click is part of the step that set it).
    pub click: Option<PotionClick>,
}

/// `update()` (:62-78): the pending click, if any.
pub fn update(g: &mut Game) {
    let Some(click) = g.ui.potion_pop_up.click.take() else {
        return;
    };
    match click {
        PotionClick::Use { slot, target } => use_click(g, slot, target),
        PotionClick::Discard { slot } => {
            // updateInput :290-298: hbBot.clicked && potion.canDiscard()
            if potions::can_discard(g, slot) {
                // sound: display
                top_panel::destroy_potion(g, slot);
                // slot = -1, potion = null, close(): the pop-up's display state
            }
        }
    }
}

/// `updateInput()`'s use branch (:259-289) and, for a targeted potion, `updateTargetMode()`'s
/// click (:196-239).
fn use_click(g: &mut Game, slot: usize, target: Option<usize>) {
    // :259 hbTop.clicked && (!isScreenUp || potion.canUse())
    if g.ui.is_screen_up && !potions::can_use(g, slot) {
        return;
    }
    if !potions::can_use(g, slot) {
        // :278-288 SmokeBomb's BackAttack thought bubble: display
        return;
    }
    if potions::id_at(g, slot).def().target_required {
        // :264-267 targetMode = true; then updateTargetMode on the click at the hovered monster:
        // the first monster in list order whose hitbox is hovered and that is not dying (the
        // input's target, which the oracle reads back from `hoveredMonster`).
        let Some(k) = target else {
            unreachable!("a targeted potion's input names its target (input::is_legal)")
        };
        let m = g.mons.list[k].r;
        // :221-223 Surrounded (Act 4): the player faces the monster.
        if has_power(g, Creature::Player, PowerId::Surrounded) {
            g.player.c.flip_horizontal = g.mons.list[k].c.draw_x < g.player.c.draw_x;
        }
        // :225 metricData.potions_floor_usage: not modelled
        potions::use_(g, slot, Some(Creature::Monster(m)));
        if g.room.phase == RoomPhase::Combat {
            add_to_bottom(g, Action::HandCheck(HandCheckAction::new()));
        }
        on_use_potion(g);
        top_panel::destroy_potion(g, slot);
        // targetMode = false, GameCursor.hidden = false: display
    } else {
        // :268-276
        // metricData.potions_floor_usage: not modelled
        potions::use_(g, slot, None);
        on_use_potion(g);
        // sound: display
        top_panel::destroy_potion(g, slot);
    }
    // close(): display
}

/// `for (AbstractRelic r : player.relics) r.onUsePotion();` (:230-232, :271-273).
fn on_use_potion(g: &mut Game) {
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::on_use_potion(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}
