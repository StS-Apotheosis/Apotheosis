//! Java: com/megacrit/cardcrawl/relics/WristBlade.java

use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `WristBlade`.
pub struct WristBlade;

/// The generated id the class registers under (`RelicId::WristBlade`).
pub const ID: RelicId = RelicId::WristBlade;

// `new WristBlade()` (:8-10): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for WristBlade {
    /// It creates nothing.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atDamageModify(damage, c)` (:23-25).
    fn at_damage_modify(g: &Game, _i: usize, damage: f32, card: CardRef) -> f32 {
        let c = &g.cards[card];
        if c.cost_for_turn != 0 && (!c.free_to_play_once || c.cost == -1) {
            damage
        } else {
            damage + 4.0
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:13-15): text
    //   makeCopy (:18-20): the constructor (`new`)
}
