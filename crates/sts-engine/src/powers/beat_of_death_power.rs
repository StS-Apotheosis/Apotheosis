//! Java: com/megacrit/cardcrawl/powers/BeatOfDeathPower.java (A4-M; the Corrupt Heart's).

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `BeatOfDeathPower`.
pub struct BeatOfDeathPower;

/// The generated id the class registers under (`PowerId::BeatOfDeath`).
pub const ID: PowerId = PowerId::BeatOfDeath;

/// `new BeatOfDeathPower(owner, amount)` (:19-27): BUFF; `description`, `updateDescription` and
/// `loadRegion` are text and images.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    p.ty = PowerType::Buff;
    p
}

impl PowerClass for BeatOfDeathPower {
    /// Ported in full (A4-M).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onAfterUseCard(card, action)` (:30-38): after every card the player plays, a THORNS hit
    /// of `amount` from the owner at the player, at the bottom of the queue (`BLUNT_LIGHT`:
    /// cosmetic; `flash` and `updateDescription` are display).
    fn on_after_use_card(g: &mut Game, p: PowerRef, _card: CardRef, _action: &mut UseCardAction) {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let info = DamageInfo::new(Some(owner), amount, DamageType::Thorns);
        let a = DamageAction::new(g, Some(Creature::Player), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:41-43): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monsters::MonRef;

    /// :19-27: BUFF with the amount given, the base priority.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(2));
        let p = new(owner, 2);
        assert_eq!(
            (p.id, p.owner, p.amount, p.ty, p.priority),
            (ID, owner, 2, PowerType::Buff, 5)
        );
    }
}
