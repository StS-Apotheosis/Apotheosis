//! Java: com/megacrit/cardcrawl/powers/PoisonPower.java
//!
//! No Ironclad source applies poison: the slimes' constructors take a poison amount, which every
//! caller passes as 0 (J:helpers/MonsterHelper.java, J:monsters/exordium/*Slime_L.java,
//! SlimeBoss.java; the S/M slimes keep `content_missing` on that unreachable branch). The
//! Silent's sources (Deadly Poison first, S10's shared leaf unit) deal it in lockstep; its hooks
//! are also pinned by Java-cited unit tests (`tests/it/m2_potions.rs`).

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::poison_lose_hp_action::PoisonLoseHpAction;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{PowerType, RoomPhase};
use crate::generated::ids::PowerId;
use crate::monsters::monster_group;
use crate::powers::{Power, PowerClass, PowerData, PowerRef, abstract_power};

/// `PoisonPower`.
pub struct PoisonPower;

/// The generated id the class registers under (`PowerId::Poison`).
pub const ID: PowerId = PowerId::Poison;

crate::java_fields! {
    /// J:powers/PoisonPower.java:18
    pub struct Fields {
        source: Option<Creature> = "source",
    }
}

/// `new PoisonPower(owner, source, poisonAmt)` (:20-34).
pub fn new(owner: Creature, source: Creature, poison_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.data = PowerData::Poison(Fields {
        source: Some(source),
    });
    p.amount = poison_amt;
    if p.amount >= 9999 {
        p.amount = 9999;
    }
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Debuff;
    p.is_turn_based = true;
    p
}

impl PowerClass for PoisonPower {
    /// Ported with everything it creates (PoisonLoseHpAction); Deadly Poison deals it.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `stackPower(stackAmount)` (:51-56): the base stacking; the CATALYST achievement is the
    /// Silent's.
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        abstract_power::stack_power(g, p, amount);
    }

    /// `atStartOfTurn()` (:59-64).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        if g.room.phase == RoomPhase::Combat && !monster_group::are_monsters_basically_dead(g) {
            // flashWithoutSound: cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let source = Self::f(g, p).source;
            let a = PoisonLoseHpAction::new(Some(owner), source, amount);
            add_to_bottom(g, Action::PoisonLoseHp(a));
        }
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:37-39): sound
    //   updateDescription (:42-48): text
}
