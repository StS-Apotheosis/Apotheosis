//! Java: com/megacrit/cardcrawl/powers/VulnerablePower.java

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::characters::abstract_player::has_relic;
use crate::cov;
use crate::coverage::Cov;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::{PowerId, RelicId};
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `VulnerablePower`.
pub struct VulnerablePower;

/// The generated id the class registers under (`PowerId::Vulnerable`).
pub const ID: PowerId = PowerId::Vulnerable;

crate::java_fields! {
    /// J:powers/VulnerablePower.java:17
    pub struct Fields {
        just_applied: bool = "justApplied",
    }
}

/// `new VulnerablePower(owner, amount, isSourceMonster)` (:21-34). It takes `&mut Game` only to
/// count [`Cov::VulnMonsterSourcedOnPlayer`] (a monster-sourced Vulnerable made for the player).
pub fn new(g: &mut Game, owner: Creature, amount: i32, is_source_monster: bool) -> Power {
    if owner.is_player() && is_source_monster {
        cov!(g, Cov::VulnMonsterSourcedOnPlayer);
    }
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    let just_applied = g.am.turn_has_ended && is_source_monster;
    p.data = PowerData::Vulnerable(Fields { just_applied });
    p.ty = PowerType::Debuff;
    p.is_turn_based = true;
    p
}

impl PowerClass for VulnerablePower {
    /// Ported in full (M0).
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atEndOfRound()` (:36-47).
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        let owner = g.powers[p].owner;
        if Self::f(g, p).just_applied {
            Self::f_mut(g, p).just_applied = false;
            if owner.is_player() {
                cov!(g, Cov::VulnOnPlayerCleared);
            }
        } else if g.powers[p].amount == 0 {
            cov!(g, Cov::DebuffRemoveAtAmount0);
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(a));
        } else {
            if owner.is_player() {
                cov!(g, Cov::VulnOnPlayerReduced);
            }
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    /// `atDamageReceive(damage, type)` (:69-79).
    fn at_damage_receive(g: &Game, p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        if ty == DamageType::Normal {
            let owner = g.powers[p].owner;
            if owner.is_player() && has_relic(g, RelicId::OddMushroom) {
                damage * 1.25
            } else if !owner.is_player() && has_relic(g, RelicId::PaperFrog) {
                damage * 1.75
            } else {
                damage * 1.5
            }
        } else {
            damage
        }
    }

    /// Not a Java override: VulnerablePower inherits AbstractPower's empty `onRemove()`
    /// (J:powers/AbstractPower.java:364). It exists to count
    /// [`Cov::VulnOnPlayerRemovedViaReduce`]; as for Weak (`weak_power`), a
    /// removal with the amount still positive is the one a `ReducePowerAction` queued.
    fn on_remove(g: &mut Game, p: PowerRef) {
        if g.powers[p].owner.is_player() && g.powers[p].amount > 0 {
            cov!(g, Cov::VulnOnPlayerRemovedViaReduce);
        }
    }
}
