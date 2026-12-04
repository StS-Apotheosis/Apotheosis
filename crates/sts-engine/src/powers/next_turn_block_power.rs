//! Java: com/megacrit/cardcrawl/powers/NextTurnBlockPower.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `NextTurnBlockPower`.
pub struct NextTurnBlockPower;

/// The generated id the class registers under (`PowerId::NextTurnBlock`).
pub const ID: PowerId = PowerId::NextTurnBlock;

/// `new NextTurnBlockPower(owner, armorAmt, newName)` (:18-25): the base BUFF, not
/// turn-based. `newName` only sets the display `name` (Self-Forming Clay passes its own name);
/// nothing reads a power's `name` for this class (removal is by id).
pub fn new(owner: Creature, armor_amt: i32, _new_name: &'static str) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = armor_amt;
    // updateDescription, loadRegion: text and images only
    p
}

/// `new NextTurnBlockPower(owner, armorAmt)` (:27-29): `this(owner, armorAmt, NAME)`.
pub fn new_2(owner: Creature, armor_amt: i32) -> Power {
    new(owner, armor_amt, "Next Turn Block")
}

impl PowerClass for NextTurnBlockPower {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:37-42): both at the bottom, the block first, then the removal by id.
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        // flash, FlashAtkImgEffect (an effectList entry): cosmetic
        let owner = g.powers[p].owner;
        let amount = g.powers[p].amount;
        let block = GainBlockAction::new(Some(owner), Some(owner), amount);
        add_to_bottom(g, Action::GainBlock(block));
        let remove = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
        add_to_bottom(g, Action::RemoveSpecificPower(remove));
    }

    // Overrides with no logic to port:
    //   updateDescription (:32-34): text
}
