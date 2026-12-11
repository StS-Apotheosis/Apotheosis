//! Java: com/megacrit/cardcrawl/relics/Cauldron.java
//!
//! A shop relic whose `onEquip` puts five random potions (on `potionRng`) into the room's rewards
//! and opens the labelled reward screen, then drops the card reward its `setupItemReward` added
//! (unseen: its rarities are a hidden draw of `crate::know`); SKIP is the overlay cancel button
//! there (DESIGN §4.10 V33).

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
    /// `setupItemReward` drew). Not Java: that reward's rarities moved `cardBlizzRandomizer`
    /// unseen, recorded as hidden (`crate::know`, `g.know.card_roll`).
    fn on_equip(g: &mut Game, _i: usize) {
        for _ in 0..5 {
            let p = potion_helper::get_random_potion(g);
            abstract_room::add_potion_object_to_rewards(g, p);
        }
        let hidden = crate::know::begin_hidden_card_draw(g);
        combat_reward_screen::open_labelled(g);
        if g.error.is_some() {
            crate::know::end_hidden_card_draw(g, hidden, 0);
            return;
        }
        // getCurrRoom().rewardPopOutTimer = 0.0F: readiness only
        let remove =
            g.ui.combat_reward
                .rewards
                .iter()
                .position(|r| r.ty == RewardType::Card);
        let mut unseen = 0;
        if let Some(k) = remove {
            unseen = g.ui.combat_reward.rewards.remove(k).cards.len();
        }
        crate::know::end_hidden_card_draw(g, hidden, unseen);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:42-44): the constructor (`new`)
}
