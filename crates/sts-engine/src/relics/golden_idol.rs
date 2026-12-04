//! Java: com/megacrit/cardcrawl/relics/GoldenIdol.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `GoldenIdol`.
pub struct GoldenIdol;

/// The generated id the class registers under (`RelicId::GoldenIdol`).
pub const ID: RelicId = RelicId::GoldenIdol;

// `new GoldenIdol()` (:7-9): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for GoldenIdol {
    /// The class has no hook (:7-19): its effect is `RewardItem.applyGoldBonus`'s 25% on GOLD
    /// items outside a TreasureRoom (`rewards::reward_item::gold_bonus_applies`, read live, so a
    /// Golden Idol obtained mid-run counts from the next reward on).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:12-14): text
    //   makeCopy (:17-19): the constructor (`new`)
}
