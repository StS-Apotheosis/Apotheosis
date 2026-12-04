//! Java: com/megacrit/cardcrawl/powers/LoopPower.java

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::orbs;
use crate::powers::{Power, PowerClass, PowerRef};

/// `LoopPower`.
pub struct LoopPower;

/// The generated id the class registers under (`PowerId::Loop`).
pub const ID: PowerId = PowerId::Loop;

/// `new LoopPower(owner, amt)` (:14-21).
pub fn new(owner: Creature, amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for LoopPower {
    /// Ported in full (the multi-character port's wave unit D-m20-25).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:24-33).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        if !g.player.orbs.is_empty() {
            // flash: cosmetic
            let amount = g.powers[p].amount;
            for _ in 0..amount {
                // `orbs.get(0)` is read afresh each pass; neither hook changes the list.
                orbs::on_start_of_turn(g, 0);
                orbs::on_end_of_turn(g, 0);
            }
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:36-42): text
}
