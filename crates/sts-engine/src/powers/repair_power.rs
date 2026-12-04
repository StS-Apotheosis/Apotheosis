//! Java: com/megacrit/cardcrawl/powers/RepairPower.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `RepairPower`.
pub struct RepairPower;

/// The generated id the class registers under (`PowerId::Repair`).
pub const ID: PowerId = PowerId::Repair;

/// `new RepairPower(owner, amount)` (:15-22).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for RepairPower {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onVictory()` (:30-35).
    /// `p.heal(amount)` on `AbstractDungeon.player` (the owner is always the player: Self Repair
    /// applies it to `p`) while alive.
    fn on_victory(g: &mut Game, p: PowerRef) {
        if g.player.c.hp > 0 {
            let amount = g.powers[p].amount;
            abstract_player::heal(g, amount);
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-27): text
}
