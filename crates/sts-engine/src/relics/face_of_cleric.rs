//! Java: com/megacrit/cardcrawl/relics/FaceOfCleric.java

use crate::canonical::fields::NoFields;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `FaceOfCleric`.
pub struct FaceOfCleric;

/// The generated id the class registers under (`RelicId::FaceOfCleric`).
pub const ID: RelicId = RelicId::FaceOfCleric;

// `new FaceOfCleric()` (:8-10): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for FaceOfCleric {
    /// It creates nothing.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onVictory()` (:18-21): one more max HP, healed at once (`increaseMaxHp(1, true)`, the
    /// base `AbstractCreature` method: its `heal(amount, true)` goes through the relics'
    /// `onPlayerHeal`, so Mark of the Bloom keeps the max HP but not the heal).
    fn on_victory(g: &mut Game, _i: usize) {
        // flash: cosmetic
        creature::increase_max_hp(g, Creature::Player, 1, true);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:13-15): text
    //   makeCopy (:24-26): the constructor (`new`)
}
