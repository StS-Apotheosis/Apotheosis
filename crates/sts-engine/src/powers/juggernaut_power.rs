//! Java: com/megacrit/cardcrawl/powers/JuggernautPower.java

use crate::actions::Action;
use crate::actions::common::damage_random_enemy_action::DamageRandomEnemyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `JuggernautPower`.
pub struct JuggernautPower;

/// The generated id the class registers under (`PowerId::Juggernaut`).
pub const ID: PowerId = PowerId::Juggernaut;

/// `new JuggernautPower(owner, newAmount)` (:16-23).
pub fn new(owner: Creature, new_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = new_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for JuggernautPower {
    /// Everything it creates (DamageRandomEnemyAction and its DamageAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onGainedBlock(blockAmount)` (:26-33): a THORNS hit of `amount` (read now) on a random
    /// monster, at the bottom.
    fn on_gained_block(g: &mut Game, p: PowerRef, block: f32) {
        if block > 0.0 {
            // flash: cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let info = DamageInfo::new(Some(owner), amount, DamageType::Thorns);
            // AttackEffect.SLASH_HORIZONTAL: cosmetic
            let a = DamageRandomEnemyAction::new(info);
            add_to_bottom(g, Action::DamageRandomEnemy(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:36-38): text
}
