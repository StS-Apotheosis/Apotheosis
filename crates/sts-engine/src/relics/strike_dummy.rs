//! Java: com/megacrit/cardcrawl/relics/StrikeDummy.java

use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::game::Game;
use crate::generated::enums::CardTags;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `StrikeDummy`.
pub struct StrikeDummy;

/// The generated id the class registers under (`RelicId::StrikeDummy`).
pub const ID: RelicId = RelicId::StrikeDummy;

// `new StrikeDummy()` (:8-10): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for StrikeDummy {
    /// Ported in full (M2 R1b).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atDamageModify(damage, c)` (:18-20): `damage + 3.0F` for a card tagged STRIKE (a float
    /// add; tags are set only by constructors in scope, so the jar dump's are exact).
    fn at_damage_modify(g: &Game, _i: usize, damage: f32, card: CardRef) -> f32 {
        if g.cards[card].def().base.has_tag(CardTags::Strike) {
            damage + 3.0
        } else {
            damage
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:13-15): text
    //   makeCopy (:23-25): the constructor (`new`)
}
