//! Java: com/megacrit/cardcrawl/relics/Cauldron.java
//!
//! A shop relic whose `onEquip` puts five random potions (on `potionRng`) into the room's rewards
//! and opens the labelled reward screen, then drops the card reward its `setupItemReward` added;
//! SKIP is the overlay cancel button there (DESIGN §4.10 V33).

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::helpers::potion_helper;
use crate::relics::RelicClass;
use crate::rewards::reward_item::RewardType;
use crate::rooms::abstract_room;
use crate::screens::combat_reward_screen;

/// `Cauldron`.
pub struct Cauldron;

/// The generated id the class registers under (`RelicId::Cauldron`).
pub const ID: RelicId = RelicId::Cauldron;

// `new Cauldron()` (:10-12): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for Cauldron {
    /// Every override is ported (`onEquip`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:20-39): five `addPotionToRewards(PotionHelper.getRandomPotion())` (each one
    /// `potionRng` draw), `combatRewardScreen.open(DESCRIPTIONS[1])`, `rewardPopOutTimer = 0`
    /// (readiness), then the first CARD item of the screen's list removed (the card reward
    /// `setupItemReward` drew).
    fn on_equip(g: &mut Game, _i: usize) {
        for _ in 0..5 {
            let p = potion_helper::get_random_potion(g);
            abstract_room::add_potion_object_to_rewards(g, p);
        }
        combat_reward_screen::open_labelled(g);
        if g.error.is_some() {
            return;
        }
        // getCurrRoom().rewardPopOutTimer = 0.0F: readiness only
        let remove =
            g.ui.combat_reward
                .rewards
                .iter()
                .position(|r| r.ty == RewardType::Card);
        if let Some(k) = remove {
            g.ui.combat_reward.rewards.remove(k);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:42-44): the constructor (`new`)
}
