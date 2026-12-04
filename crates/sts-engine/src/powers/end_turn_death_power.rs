//! Java: com/megacrit/cardcrawl/powers/watcher/EndTurnDeathPower.java

use crate::actions::Action;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `EndTurnDeathPower`.
pub struct EndTurnDeathPower;

/// The generated id the class registers under (`PowerId::EndTurnDeath`).
pub const ID: PowerId = PowerId::EndTurnDeath;

/// `new EndTurnDeathPower(owner)` (:16-23).
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = -1; // :20
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for EndTurnDeathPower {
    /// Everything it creates (LoseHPAction, RemoveSpecificPowerAction, the cosmetic
    /// VFXAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:31-36).
    /// The owner loses 99999 HP, then the power goes; all at the bottom.
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        let owner = g.powers[p].owner;
        // :32 flash: cosmetic
        // :33 the VFXAction of a LightningEffect takes its queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :34
        let a = LoseHPAction::new(Some(owner), Some(owner), 99999);
        add_to_bottom(g, Action::LoseHP(a));
        // :35
        let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
        add_to_bottom(g, Action::RemoveSpecificPower(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-28): text
}
