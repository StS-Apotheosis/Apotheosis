//! Java: com/megacrit/cardcrawl/powers/SurroundedPower.java
//!
//! Spire Shield's pre-battle power on the player (Act 4, Shield and Spear). It has no hook: the
//! mechanic is core's, read by `hasPower("Surrounded")` in `AbstractMonster.applyBackAttack`
//! (`monsters::abstract_monster::apply_back_attack`), `CardGroup.refreshHandLayout`
//! (`cards::card_group::refresh_hand_layout`), the player's targeted play and the potion
//! pop-up's targeted use (the player turns to face the target: `input::apply_input`,
//! `ui::potion_pop_up`), and the two monsters' `die`.

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass};

/// `SurroundedPower`.
pub struct SurroundedPower;

/// The generated id the class registers under (`PowerId::Surrounded`).
pub const ID: PowerId = PowerId::Surrounded;

/// `new SurroundedPower(owner)` (:11-18): `amount = -1`; the base type (BUFF) and priority;
/// `updateDescription` and `loadRegion` are text and images. (No Java instance fields; core
/// builds BackAttackPower through that class's [`PowerClass::ctor`].)
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = -1;
    p
}

impl PowerClass for SurroundedPower {
    /// Ported in full (A4-M): the class has no logic of its own.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   updateDescription (:21-23): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::enums::PowerType;

    /// :11-18: amount -1, the base BUFF type and priority 5.
    #[test]
    fn constructor() {
        let p = new(Creature::Player);
        assert_eq!(
            (p.id, p.owner, p.amount, p.ty, p.priority),
            (ID, Creature::Player, -1, PowerType::Buff, 5)
        );
    }
}
