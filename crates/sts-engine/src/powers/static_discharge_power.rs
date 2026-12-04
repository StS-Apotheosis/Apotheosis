//! Java: com/megacrit/cardcrawl/powers/StaticDischargePower.java

use crate::actions::Action;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::{OrbId, PowerId};
use crate::orbs;
use crate::powers::{Power, PowerClass, PowerRef};

/// `StaticDischargePower`.
pub struct StaticDischargePower;

/// The generated id the class registers under (`PowerId::StaticDischarge`).
pub const ID: PowerId = PowerId::StaticDischarge;

/// `new StaticDischargePower(owner, lightningAmount)` (:14-21).
pub fn new(owner: Creature, lightning_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = lightning_amount;
    // updateDescription, loadRegion: text and image
    p
}

impl PowerClass for StaticDischargePower {
    /// Everything it creates (ChannelAction, Lightning) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onAttacked(info, damageAmount)` (:24-38).
    fn on_attacked(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32) -> i32 {
        let owner = g.powers[p].owner;
        if info.ty != DamageType::Thorns
            && info.ty != DamageType::HpLoss
            && info.owner.is_some()
            && info.owner != Some(owner)
            && d > 0
        {
            // flash: cosmetic
            let mut i = 0;
            while i < g.powers[p].amount {
                // `addToTop(new ChannelAction(new Lightning()))`: each on top of the last.
                let orb = orbs::new(g, OrbId::Lightning);
                add_to_top(g, Action::Channel(ChannelAction::new(orb)));
                i += 1;
            }
        }
        d
    }

    // Overrides with no logic to port:
    //   updateDescription (:41-43): text
}
