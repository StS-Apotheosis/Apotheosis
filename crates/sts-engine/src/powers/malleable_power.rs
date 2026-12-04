//! Java: com/megacrit/cardcrawl/powers/MalleablePower.java (M5 track MC, with Snake Plant).
//!
//! A monster's Malleable grows by one per unblocked NORMAL hit that leaves it alive and falls
//! back to `basePower` at the end of its own turn (`atEndOfTurn`); a player's at the end of the
//! round. No Ironclad content gives the player Malleable: that branch is ported literally.

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `MalleablePower`.
pub struct MalleablePower;

/// The generated id the class registers under (`PowerId::Malleable`).
pub const ID: PowerId = PowerId::Malleable;

crate::java_fields! {
    /// J:powers/MalleablePower.java:15
    pub struct Fields {
        base_power: i32 = "basePower",
    }
}

/// `STARTING_BLOCK` (:14).
const STARTING_BLOCK: i32 = 3;

/// `new MalleablePower(owner)` (:17-19): `this(owner, 3)`.
pub fn new(owner: Creature) -> Power {
    new_2(owner, STARTING_BLOCK)
}

/// `new MalleablePower(owner, amt)` (:21-29): the base BUFF; `amount` and `basePower` both
/// `amt`.
pub fn new_2(owner: Creature, amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amt;
    p.data = PowerData::Malleable(Fields { base_power: amt });
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for MalleablePower {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atEndOfTurn(isPlayer)` (:37-42): a monster owner's `amount` falls back to `basePower`
    /// (the end of the monsters' turn, `MonsterGroup.applyEndTurnPowers`).
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        if g.powers[p].owner != Creature::Player {
            g.powers[p].amount = Self::f(g, p).base_power;
            // updateDescription: text
        }
    }

    /// `atEndOfRound()` (:45-50): a player owner's `amount` falls back to `basePower`.
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        if g.powers[p].owner == Creature::Player {
            g.powers[p].amount = Self::f(g, p).base_power;
            // updateDescription: text
        }
    }

    /// `onAttacked(info, damageAmount)` (:53-71): a NORMAL hit from a creature that does damage
    /// but leaves the owner alive gives `amount` Block (at the top for a player owner, at the
    /// bottom for a monster), then `amount` grows by one. The damage passes unchanged.
    fn on_attacked(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32) -> i32 {
        let owner = g.powers[p].owner;
        if d < g.core(owner).hp
            && d > 0
            && info.owner.is_some()
            && info.ty == DamageType::Normal
            && info.ty != DamageType::HpLoss
        {
            // flash: cosmetic
            let amount = g.powers[p].amount;
            let a = Action::GainBlock(GainBlockAction::new(Some(owner), Some(owner), amount));
            if owner == Creature::Player {
                add_to_top(g, a);
            } else {
                add_to_bottom(g, a);
            }
            g.powers[p].amount += 1;
            // updateDescription: text
        }
        d
    }

    /// `stackPower(stackAmount)` (:74-77): `amount` and `basePower` both grow (no 999 cap, no
    /// `fontScale` or description update).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        g.powers[p].amount += amount;
        Self::f_mut(g, p).base_power += amount;
    }

    // Overrides with no logic to port:
    //   updateDescription (:32-34): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// The power on the first monster of a Snake Plant combat, its owner at `hp`.
    fn malleable(hp: i32) -> (Game, PowerRef) {
        let spec = CombatSpec::ironclad_starter(5, EncounterId::SnakePlant);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let m = g.mons.list[0].r;
        g.mons.get_mut(m).c.hp = hp;
        let p = g.powers.alloc(new(Creature::Monster(m)));
        (g, p)
    }

    /// J:powers/MalleablePower.java:53-71, 37-42: each qualifying hit grows `amount`; a hit as
    /// large as the owner's HP, a THORNS or HP_LOSS hit, an ownerless one and a zero one do not;
    /// the end of the monster's turn resets it to `basePower`.
    #[test]
    fn grows_per_hit_and_resets_at_the_monsters_turn_end() {
        let (mut g, p) = malleable(50);
        let info = DamageInfo::normal(Some(Creature::Player), 6);
        assert_eq!(MalleablePower::on_attacked(&mut g, p, &info, 6), 6);
        assert_eq!(MalleablePower::on_attacked(&mut g, p, &info, 6), 6);
        assert_eq!(g.powers[p].amount, 5);
        // Not below the owner's HP: no Block, no growth.
        assert_eq!(MalleablePower::on_attacked(&mut g, p, &info, 50), 50);
        assert_eq!(MalleablePower::on_attacked(&mut g, p, &info, 0), 0);
        let mut thorns = info;
        thorns.ty = DamageType::Thorns;
        MalleablePower::on_attacked(&mut g, p, &thorns, 6);
        let none = DamageInfo::normal(None, 6);
        MalleablePower::on_attacked(&mut g, p, &none, 6);
        assert_eq!(g.powers[p].amount, 5);
        // The player's end of round leaves a monster's alone; the end of its turn resets it.
        MalleablePower::at_end_of_round(&mut g, p);
        assert_eq!(g.powers[p].amount, 5);
        MalleablePower::at_end_of_turn(&mut g, p, false);
        assert_eq!(g.powers[p].amount, 3);
        // Stacking raises both.
        MalleablePower::stack_power(&mut g, p, 2);
        assert_eq!(
            (g.powers[p].amount, MalleablePower::f(&g, p).base_power),
            (5, 5)
        );
    }
}
