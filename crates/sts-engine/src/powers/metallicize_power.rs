//! Java: com/megacrit/cardcrawl/powers/MetallicizePower.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerCtor, PowerRef};

/// `MetallicizePower`.
pub struct MetallicizePower;

/// The generated id the class registers under (`PowerId::Metallicize`).
pub const ID: PowerId = PowerId::Metallicize;

/// `new MetallicizePower(owner, armorAmt)` (:14-21).
pub fn new(owner: Creature, armor_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = armor_amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for MetallicizePower {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// [`PowerClass::ctor`]: `new MetallicizePower(owner, armorAmt)` for the burning
    /// elite's buff (J:rooms/MonsterRoomElite.java:43-48).
    fn ctor() -> Option<PowerCtor> {
        Some(PowerCtor(new))
    }

    /// `atEndOfTurnPreEndTurnCards(isPlayer)` (:38-41).
    fn at_end_of_turn_pre_end_turn_cards(g: &mut Game, p: PowerRef, _is_player: bool) {
        // flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let a = GainBlockAction::new(Some(owner), Some(owner), amount);
        add_to_bottom(g, Action::GainBlock(a));
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:24-26): sound
    //   updateDescription (:29-35): text
}
