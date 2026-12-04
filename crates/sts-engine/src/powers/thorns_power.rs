//! Java: com/megacrit/cardcrawl/powers/ThornsPower.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `ThornsPower`.
pub struct ThornsPower;

/// The generated id the class registers under (`PowerId::Thorns`).
pub const ID: PowerId = PowerId::Thorns;

/// `new ThornsPower(owner, thornsDamage)` (:19-26): the base BUFF, not turn-based.
pub fn new(owner: Creature, thorns_damage: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = thorns_damage;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for ThornsPower {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:29-37): the base body plus `updateDescription` (text).
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        let pw = &mut g.powers[p];
        if pw.amount == -1 {
            // "does not stack" (logged)
        } else {
            // fontScale: cosmetic
            pw.amount += stack_amount;
        }
    }

    /// `onAttacked(info, damageAmount)` (:40-51): a THORNS hit back at the attacker, on top of
    /// the queue (`SLASH_HORIZONTAL`, `superFast`: cosmetic and `!FAST_MODE`-only).
    fn on_attacked(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32) -> i32 {
        let owner = g.powers[p].owner;
        if info.ty != DamageType::Thorns
            && info.ty != DamageType::HpLoss
            && info.owner.is_some()
            && info.owner != Some(owner)
        {
            // flash: cosmetic
            let thorns = DamageInfo::new(Some(owner), g.powers[p].amount, DamageType::Thorns);
            let a = DamageAction::new(g, info.owner, DamageInfoRef::Owned(thorns));
            add_to_top(g, Action::Damage(a));
        }
        d
    }

    // Overrides with no logic to port:
    //   updateDescription (:54-56): text
}
