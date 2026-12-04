//! Java: com/megacrit/cardcrawl/powers/PainfulStabsPower.java (M5, Book of Stabbing). The hook
//! runs from `AbstractPlayer.damage` over the attacker's powers
//! (J:characters/AbstractPlayer.java:1665-1669), with the HP the player actually lost.

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::{CardId, PowerId};
use crate::powers::{Power, PowerClass, PowerRef};

/// `PainfulStabsPower`.
pub struct PainfulStabsPower;

/// The generated id the class registers under (`PowerId::PainfulStabs`).
pub const ID: PowerId = PowerId::PainfulStabs;

/// `new PainfulStabsPower(owner)` (:16-23): amount -1 (it does not stack), the base BUFF type
/// and priority; `updateDescription` and `loadRegion` are text and images.
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = -1;
    p
}

impl PowerClass for PainfulStabsPower {
    /// Ported in full (M5): the Wound (status, ported) and MakeTempCardInDiscardAction.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onInflictDamage(info, damageAmount, target)` (:31-35): unblocked damage that is not
    /// THORNS queues one Wound into the discard pile at the bottom (the `new Wound()` is the
    /// action's template, built here as Java builds it).
    fn on_inflict_damage(g: &mut Game, _p: PowerRef, info: &DamageInfo, d: i32, _target: Creature) {
        if d > 0 && info.ty != DamageType::Thorns {
            let tmpl = abstract_card::make_copy(CardId::Wound, &mut g.ids);
            let c = g.cards.push(tmpl);
            let a = MakeTempCardInDiscardAction::new(c, 1);
            add_to_bottom(g, Action::MakeTempCardInDiscard(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-28): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::enums::PowerType;

    /// Java-cited (J:powers/PainfulStabsPower.java:16-23): amount -1, BUFF, the base priority.
    #[test]
    fn constructor() {
        let p = new(Creature::Player);
        assert_eq!(
            (p.id, p.amount, p.ty, p.priority, p.is_turn_based),
            (ID, -1, PowerType::Buff, 5, false)
        );
    }
}
