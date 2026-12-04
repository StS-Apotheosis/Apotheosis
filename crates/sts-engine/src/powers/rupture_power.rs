//! Java: com/megacrit/cardcrawl/powers/RupturePower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, strength_power};

/// `RupturePower`.
pub struct RupturePower;

/// The generated id the class registers under (`PowerId::Rupture`).
pub const ID: PowerId = PowerId::Rupture;

/// `new RupturePower(owner, strAmt)` (:15-23).
pub fn new(owner: Creature, str_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = str_amt;
    // updateDescription: text
    p.is_post_action_power = true;
    // loadRegion: images
    p
}

impl PowerClass for RupturePower {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `wasHPLost(info, damageAmount)` (:26-31): HP the owner lost to its own damage.
    fn was_hp_lost(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32) {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        if d > 0 && info.owner == Some(owner) {
            // flash: cosmetic
            let s = strength_power::new(owner, amount);
            let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, amount);
            add_to_top(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:34-36): text
}
