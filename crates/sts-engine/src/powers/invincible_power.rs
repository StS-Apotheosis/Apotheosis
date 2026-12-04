//! Java: com/megacrit/cardcrawl/powers/InvinciblePower.java (A4-M; the Corrupt Heart's).
//!
//! The cap on the HP its owner can lose between two of its turn starts: `onAttackedToChangeDamage`
//! (after Block, in the owner's `damage`, J:monsters/AbstractMonster.java:613-717) clamps every
//! hit to what is left and spends it, and `atStartOfTurn` (the monsters' pre-turn logic) refills
//! it.

use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `InvinciblePower`.
pub struct InvinciblePower;

/// The generated id the class registers under (`PowerId::Invincible`).
pub const ID: PowerId = PowerId::Invincible;

crate::java_fields! {
    /// J:powers/InvinciblePower.java:13
    pub struct Fields {
        max_amt: i32 = "maxAmt",
    }
}

/// `new InvinciblePower(owner, amount)` (:15-24): `maxAmt = amount`, priority 99; the base type
/// (BUFF); `updateDescription` and `loadRegion` are text and images.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    p.data = PowerData::Invincible(Fields { max_amt: amount });
    p.priority = 99;
    p
}

impl PowerClass for InvinciblePower {
    /// Ported in full (A4-M).
    const PORTED: bool = true;
    type Fields = Fields;

    /// `onAttackedToChangeDamage(info, damageAmount)` (:27-39): the hit is clamped to `amount`,
    /// which it then spends (never below 0).
    fn on_attacked_to_change_damage(g: &mut Game, p: PowerRef, _info: &DamageInfo, d: i32) -> i32 {
        let mut damage_amount = d;
        let pw = &mut g.powers[p];
        if damage_amount > pw.amount {
            damage_amount = pw.amount;
        }
        pw.amount -= damage_amount;
        if pw.amount < 0 {
            pw.amount = 0;
        }
        // updateDescription: text
        damage_amount
    }

    /// `atStartOfTurn()` (:42-45): `amount = maxAmt`.
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        let max_amt = Self::f(g, p).max_amt;
        g.powers[p].amount = max_amt;
        // updateDescription: text
    }

    // Overrides with no logic to port:
    //   updateDescription (:48-54): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::enums::{DamageType, PowerType};
    use crate::monsters::MonRef;

    /// :15-24 and :27-45: priority 99, `maxAmt`; a hit above what is left is clamped and spends
    /// the rest, a later one is clamped to 0; the turn start refills.
    #[test]
    fn caps_and_refills() {
        let mut g = Game::new(1);
        let owner = Creature::Monster(MonRef(0));
        let pw = new(owner, 300);
        assert_eq!(
            (pw.id, pw.amount, pw.priority, pw.ty),
            (ID, 300, 99, PowerType::Buff)
        );
        let p = g.powers.alloc(pw);
        let info = DamageInfo::new(Some(Creature::Player), 0, DamageType::Normal);
        assert_eq!(
            InvinciblePower::on_attacked_to_change_damage(&mut g, p, &info, 120),
            120
        );
        assert_eq!(g.powers[p].amount, 180);
        assert_eq!(
            InvinciblePower::on_attacked_to_change_damage(&mut g, p, &info, 500),
            180
        );
        assert_eq!(g.powers[p].amount, 0);
        assert_eq!(
            InvinciblePower::on_attacked_to_change_damage(&mut g, p, &info, 7),
            0
        );
        assert_eq!(g.powers[p].amount, 0);
        InvinciblePower::at_start_of_turn(&mut g, p);
        assert_eq!(g.powers[p].amount, 300);
    }
}
