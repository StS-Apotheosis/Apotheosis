//! Java: com/megacrit/cardcrawl/powers/AbstractPower.java — the base bodies of the hooks that do
//! something (the no-op bases are inlined in the dispatchers of [`super`]).

use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::num::jfloor;
use crate::powers::PowerRef;

/// `atDamageGive(float, DamageType)` (:221-223).
pub fn at_damage_give(damage: f32, _ty: DamageType) -> f32 {
    damage
}

/// `atDamageReceive(float, DamageType)` (:233-235).
pub fn at_damage_receive(damage: f32, _ty: DamageType) -> f32 {
    damage
}

/// `atDamageFinalGive(float, DamageType)` (:225-227).
pub fn at_damage_final_give(damage: f32, _ty: DamageType) -> f32 {
    damage
}

/// `atDamageFinalReceive(float, DamageType)` (:229-231).
pub fn at_damage_final_receive(damage: f32, _ty: DamageType) -> f32 {
    damage
}

/// `modifyBlock(float)` (:338-340).
pub fn modify_block(block: f32) -> f32 {
    block
}

/// `onPlayerGainedBlock(float)` (:353-355): `MathUtils.floor(blockAmount)`.
pub fn on_player_gained_block_f(block: f32) -> i32 {
    jfloor(block)
}

/// `stackPower(stackAmount)` (:143-150).
pub fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
    let pw = &mut g.powers[p];
    if pw.amount == -1 {
        // "does not stack" (logged)
    } else {
        // fontScale: cosmetic
        pw.amount += stack_amount;
    }
}

/// `reducePower(reduceAmount)` (:152-160).
pub fn reduce_power(g: &mut Game, p: PowerRef, reduce_amount: i32) {
    let pw = &mut g.powers[p];
    if pw.amount - reduce_amount <= 0 {
        pw.amount = 0;
    } else {
        pw.amount -= reduce_amount;
    }
}
