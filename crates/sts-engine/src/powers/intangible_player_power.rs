//! Java: com/megacrit/cardcrawl/powers/IntangiblePlayerPower.java
//!
//! Its other effect is a core site: `AbstractPlayer.damage` caps the damage at 1
//! (J:characters/AbstractPlayer.java; `abstract_player::damage`), as `AbstractMonster.damage`
//! does for a monster holding it.

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `IntangiblePlayerPower`.
pub struct IntangiblePlayerPower;

/// The generated id the class registers under (`PowerId::IntangiblePlayer`).
pub const ID: PowerId = PowerId::IntangiblePlayer;

/// `new IntangiblePlayerPower(owner, turns)` (:16-24): a BUFF (the default type), priority 75.
pub fn new(owner: Creature, turns: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = turns;
    // updateDescription, loadRegion: text and images only
    p.priority = 75;
    p
}

impl PowerClass for IntangiblePlayerPower {
    /// It creates ReducePowerAction and RemoveSpecificPowerAction, both ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atDamageFinalReceive(damage, type)` (:32-38): at most 1, of any type.
    fn at_damage_final_receive(_g: &Game, _p: PowerRef, damage: f32, _ty: DamageType) -> f32 {
        if damage > 1.0 { 1.0 } else { damage }
    }

    /// `atEndOfRound()` (:46-53): removed at amount 0, else reduced by one, at the bottom.
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        // flash: cosmetic
        let owner = g.powers[p].owner;
        if g.powers[p].amount == 0 {
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(a));
        } else {
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:27-29): sound
    //   updateDescription (:41-43): text
}
