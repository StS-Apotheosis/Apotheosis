//! Java: com/megacrit/cardcrawl/powers/ConstrictedPower.java (M5, the Spire Growth's CONSTRICT on
//! the player).

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `ConstrictedPower`.
pub struct ConstrictedPower;

/// The generated id the class registers under (`PowerId::Constricted`).
pub const ID: PowerId = PowerId::Constricted;

crate::java_fields! {
    /// J:powers/ConstrictedPower.java:14
    pub struct Fields {
        source: Option<Creature> = "source",
    }
}

/// `new ConstrictedPower(target, source, fadeAmt)` (:16-26): owner `target`, the `source`
/// field, `amount = fadeAmt`, type DEBUFF, priority 105; `updateDescription` and `loadRegion`
/// are text and images.
pub fn new(target: Creature, source: Creature, fade_amt: i32) -> Power {
    let mut p = Power::base(ID, target);
    p.amount = fade_amt;
    p.ty = PowerType::Debuff;
    p.priority = 105;
    p.data = PowerData::Constricted(Fields {
        source: Some(source),
    });
    p
}

impl PowerClass for ConstrictedPower {
    /// Ported in full (M5): everything it queues (DamageAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atEndOfTurn(isPlayer)` (:39-43): a `DamageAction` on its owner of `new DamageInfo(source,
    /// amount, THORNS)` at the bottom (`flashWithoutSound`, the sound: cosmetic). THORNS passes
    /// DamageAction's cancel and dying-owner checks, so it hits after the source died too
    /// (J:actions/common/DamageAction.java:55-62).
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let source = Self::f(g, p).source;
        let info = DamageInfo::new(source, amount, DamageType::Thorns);
        let a = DamageAction::new(g, Some(owner), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:29-31): sound
    //   updateDescription (:34-36): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monsters::MonRef;

    /// Java-cited (J:powers/ConstrictedPower.java:16-26): owner, source, amount, DEBUFF,
    /// priority 105.
    #[test]
    fn constructor() {
        let src = Creature::Monster(MonRef(0));
        let p = new(Creature::Player, src, 10);
        assert_eq!(
            (p.id, p.owner, p.amount, p.ty, p.priority),
            (ID, Creature::Player, 10, PowerType::Debuff, 105)
        );
        assert_eq!(p.data, PowerData::Constricted(Fields { source: Some(src) }));
    }
}
