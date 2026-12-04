//! Java: com/megacrit/cardcrawl/powers/watcher/DevaPower.java

use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef, abstract_power};

/// `DevaPower`.
pub struct DevaPower;

/// The generated id the class registers under (`PowerId::DevaForm`).
pub const ID: PowerId = PowerId::DevaForm;

crate::java_fields! {
    /// J:powers/watcher/DevaPower.java:14
    pub struct Fields {
        energy_gain_amount: i32 = "energyGainAmount",
    }
}

/// `new DevaPower(owner)` (:16-24).
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = 1;
    p.data = PowerData::DevaForm(Fields {
        energy_gain_amount: 1,
    });
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for DevaPower {
    /// Everything it creates (nothing queued) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `stackPower(stackAmount)` (:27-30).
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        // :28 super.stackPower(stackAmount)
        abstract_power::stack_power(g, p, stack_amount);
        // :29 energyGainAmount++
        let f = Self::f_mut(g, p);
        f.energy_gain_amount = f.energy_gain_amount.wrapping_add(1);
    }

    /// `onEnergyRecharge()` (:42-47).
    fn on_energy_recharge(g: &mut Game, p: PowerRef) {
        // flash: cosmetic
        let gain = Self::f(g, p).energy_gain_amount;
        abstract_player::gain_energy(g, gain);
        let amount = g.powers[p].amount;
        let f = Self::f_mut(g, p);
        f.energy_gain_amount = f.energy_gain_amount.wrapping_add(amount);
    }

    // Overrides with no logic to port:
    //   updateDescription (:33-39): text
}
