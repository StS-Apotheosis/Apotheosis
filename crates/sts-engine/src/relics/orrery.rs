//! Java: com/megacrit/cardcrawl/relics/Orrery.java
//!
//! A shop relic whose `onEquip` adds four card rewards to the room and opens the labelled reward
//! screen (whose `setupItemReward` adds a fifth outside a TreasureRoom or RestRoom); SKIP is the
//! overlay cancel button there (DESIGN §4.10 V33).

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::rooms::abstract_room;
use crate::screens::combat_reward_screen;

/// `Orrery`.
pub struct Orrery;

/// The generated id the class registers under (`RelicId::Orrery`).
pub const ID: RelicId = RelicId::Orrery;

// `new Orrery()` (:8-10): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for Orrery {
    /// Every override is ported (`onEquip`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:18-25): `addCardToRewards()` four times (each `getRewardCards()` on
    /// `cardRng`), `combatRewardScreen.open(DESCRIPTIONS[1])`, `rewardPopOutTimer = 0`
    /// (readiness).
    fn on_equip(g: &mut Game, _i: usize) {
        for _ in 0..4 {
            abstract_room::add_card_to_rewards(g);
            if g.error.is_some() {
                return;
            }
        }
        combat_reward_screen::open_labelled(g);
        // getCurrRoom().rewardPopOutTimer = 0.0F: readiness only
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:13-15): text
    //   makeCopy (:28-30): the constructor (`new`)
}
