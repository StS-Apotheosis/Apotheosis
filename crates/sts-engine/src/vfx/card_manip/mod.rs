//! Java: com/megacrit/cardcrawl/vfx/cardManip/

pub mod exhaust_card_effect;
pub mod show_card_and_add_to_discard_effect;
pub mod show_card_and_add_to_draw_pile_effect;
pub mod show_card_and_add_to_hand_effect;
pub mod show_card_and_obtain_effect;

use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::PowerId;

/// `AbstractDungeon.player.hasPower("MasterRealityPower")`, which the card-making effects and
/// actions test before upgrading a new card (the Watcher's Master Reality; 12 Java sites,
/// docs/research/2026-11-22-multichar/census/machinery.md M8). An id read: no Ironclad content
/// applies the power.
pub fn has_master_reality_power(g: &Game) -> bool {
    has_power(g, Creature::Player, PowerId::MasterRealityPower)
}
