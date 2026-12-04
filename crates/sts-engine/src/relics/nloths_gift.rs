//! Java: com/megacrit/cardcrawl/relics/NlothsGift.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `NlothsGift`.
pub struct NlothsGift;

/// The generated id the class registers under (`RelicId::NlothsGift`).
pub const ID: RelicId = RelicId::NlothsGift;

// `new NlothsGift()` (:7-9): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for NlothsGift {
    /// Every override is ported (`changeRareCardRewardChance`). Flipped with track E's
    /// out-of-combat relic batch (`@implemented` grows).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `changeRareCardRewardChance(rareCardChance)` (:17-19): `rareCardChance * 3` (an int
    /// product; `MULTIPLIER` is an unused float).
    fn change_rare_card_reward_chance(_g: &mut Game, _i: usize, rare_card_chance: i32) -> i32 {
        rare_card_chance.wrapping_mul(3)
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:12-14): text
    //   makeCopy (:22-24): the constructor (`new`)
}
