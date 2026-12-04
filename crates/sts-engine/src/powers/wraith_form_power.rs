//! Java: com/megacrit/cardcrawl/powers/WraithFormPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, dexterity_power};

/// `WraithFormPower`.
pub struct WraithFormPower;

/// The generated id the class registers under (`PowerId::WraithFormV2`).
pub const ID: PowerId = PowerId::WraithFormV2;

/// `new WraithFormPower(owner, amount)` (:15-24).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p.can_go_negative = true;
    p.ty = PowerType::Debuff;
    p
}

impl PowerClass for WraithFormPower {
    /// Everything it creates (ApplyPowerAction, DexterityPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(isPlayer)` (:27-29).
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        // :28 the player (AbstractDungeon.player), not the owner, as source, target and holder
        let amount = g.powers[p].amount;
        let power = dexterity_power::new(Creature::Player, amount);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            amount,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `stackPower(stackAmount)` (:32-35).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // :33 fontScale: render only
        g.powers[p].amount += amount;
    }

    // Overrides with no logic to port:
    //   updateDescription (:38-40): text
}
