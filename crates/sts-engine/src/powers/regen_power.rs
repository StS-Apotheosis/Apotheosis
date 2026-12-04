//! Java: com/megacrit/cardcrawl/powers/RegenPower.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::unique::regen_action::RegenAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, abstract_power};

/// `RegenPower`.
pub struct RegenPower;

/// The generated id the class registers under (`PowerId::Regeneration`).
pub const ID: PowerId = PowerId::Regeneration;

/// `new RegenPower(owner, heal)` (:14-22).
pub fn new(owner: Creature, heal: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = heal;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Buff;
    p
}

impl PowerClass for RegenPower {
    /// Everything it creates (RegenAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(isPlayer)` (:30-33): the heal goes to the top of the queue.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        // flashWithoutSound: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        add_to_top(g, Action::Regen(RegenAction::new(Some(owner), amount)));
    }

    /// `stackPower(stackAmount)` (:36-38): `super.stackPower(stackAmount)`.
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        abstract_power::stack_power(g, p, amount);
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-27): text
}
