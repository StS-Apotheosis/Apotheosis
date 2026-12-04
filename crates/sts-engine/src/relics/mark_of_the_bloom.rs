//! Java: com/megacrit/cardcrawl/relics/MarkOfTheBloom.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `MarkOfTheBloom`.
pub struct MarkOfTheBloom;

/// The generated id the class registers under (`RelicId::MarkOfTheBloom`).
pub const ID: RelicId = RelicId::MarkOfTheBloom;

// `new MarkOfTheBloom()` (:6-8): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for MarkOfTheBloom {
    /// Ported in full (M2 R1b). Its other effect is `AbstractPlayer.damage`'s
    /// `!hasRelic("Mark of the Bloom")` test, which skips Fairy in a Bottle and Lizard Tail at
    /// death (J:characters/AbstractPlayer.java:1705-1722, `abstract_player::damage`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onPlayerHeal(healAmount)` (:16-19): every heal becomes 0 (`flash` is cosmetic).
    fn on_player_heal(_g: &mut Game, _i: usize, _heal: i32) -> i32 {
        0
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:22-24): the constructor (`new`)
}
