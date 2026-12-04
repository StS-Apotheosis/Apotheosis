//! Java: com/megacrit/cardcrawl/powers/AngryPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, strength_power};

/// `AngryPower`.
pub struct AngryPower;

/// The generated id the class registers under (`PowerId::Angry`).
pub const ID: PowerId = PowerId::Angry;

/// `new AngryPower(owner, attackAmount)` (:15-23): `amount = attackAmount`,
/// `isPostActionPower = true`.
pub fn new(owner: Creature, attack_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = attack_amount;
    // updateDescription: text
    p.is_post_action_power = true;
    // loadRegion: images only
    p
}

impl PowerClass for AngryPower {
    /// Everything it creates (Strength through ApplyPowerAction) is ported (T5).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onAttacked(info, damageAmount)` (:26-33): a hit with an owner, `damageAmount > 0` (after
    /// block) and a type other than HP_LOSS and THORNS puts `ApplyPowerAction(owner, owner, new
    /// StrengthPower(owner, amount), amount)` on top of the queue (`flash()` is cosmetic).
    /// Returns `damageAmount` unchanged.
    fn on_attacked(g: &mut Game, p: PowerRef, info: &DamageInfo, damage_amount: i32) -> i32 {
        if info.owner.is_some()
            && damage_amount > 0
            && info.ty != DamageType::HpLoss
            && info.ty != DamageType::Thorns
        {
            let owner = g.powers[p].owner;
            let amount = g.powers[p].amount;
            let s = strength_power::new(owner, amount);
            let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, amount);
            add_to_top(g, Action::ApplyPower(a));
        }
        damage_amount
    }

    // Overrides with no logic to port:
    //   updateDescription (:36-38): text
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/AngryPower.java): the constructor and each test of `onAttacked`'s
    //! `&&` chain (:27) through the dispatcher. Lockstep reaches the trigger and zero damage
    //! (Gremlin Gang); THORNS and HP_LOSS hits and ownerless damage need cards and relics that
    //! only some loadouts bring, so these pin them.

    use super::*;
    use crate::actions::cosmetic::CosmeticClass;
    use crate::actions::game_action_manager::add_to_bottom;
    use crate::generated::enums::PowerType;
    use crate::generated::ids::EncounterId;
    use crate::monsters::MonRef;
    use crate::powers::PowerData;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// :15-23: the amount given, `isPostActionPower`, and the base's BUFF and priority.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(0));
        let p = new(owner, 2);
        assert_eq!((p.id, p.owner, p.amount, p.priority), (ID, owner, 2, 5));
        assert_eq!(p.ty, PowerType::Buff);
        assert!(p.is_post_action_power && !p.is_turn_based && !p.can_go_negative);
        assert_eq!(p.data, PowerData::None);
    }

    /// A combat with an Angry power of `amount` owned by the first monster (not in its list: the
    /// hook is called directly) and an action already queued (so the top and the bottom differ).
    fn setup(amount: i32) -> (Game, PowerRef, Creature) {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let owner = Creature::Monster(g.mons.list[0].r);
        let p = g.powers.alloc(new(owner, amount));
        add_to_bottom(&mut g, Action::cosmetic(CosmeticClass::Vfx));
        (g, p, owner)
    }

    /// :27-30: a NORMAL hit with an owner and `damageAmount > 0` puts `ApplyPowerAction(owner,
    /// owner, Strength(amount), amount)` on top; the return value is `damageAmount`.
    #[test]
    fn a_hit_queues_strength_on_top() {
        let (mut g, p, owner) = setup(2);
        let n = g.am.actions.len();
        let info = DamageInfo::new(Some(Creature::Player), 6, DamageType::Normal);
        assert_eq!(crate::powers::on_attacked(&mut g, p, &info, 5), 5);
        assert_eq!(g.am.actions.len(), n + 1);
        match g.am.actions.front() {
            Some(Action::ApplyPower(a)) => {
                assert_eq!(
                    (a.base.target, a.base.source, a.base.amount),
                    (Some(owner), Some(owner), 2)
                );
                let s = &g.powers[a.power_to_apply];
                assert_eq!((s.id, s.owner, s.amount), (PowerId::Strength, owner, 2));
            }
            other => panic!("{other:?}"),
        }
    }

    /// :27: no trigger for zero damage, an ownerless hit, HP_LOSS or THORNS.
    #[test]
    fn no_trigger_otherwise() {
        let cases = [
            (Some(Creature::Player), DamageType::Normal, 0),
            (None, DamageType::Normal, 5),
            (Some(Creature::Player), DamageType::HpLoss, 5),
            (Some(Creature::Player), DamageType::Thorns, 5),
        ];
        for (owner, ty, d) in cases {
            let (mut g, p, _) = setup(1);
            let n = g.am.actions.len();
            let info = DamageInfo::new(owner, 6, ty);
            assert_eq!(crate::powers::on_attacked(&mut g, p, &info, d), d);
            assert_eq!(g.am.actions.len(), n, "{owner:?} {ty:?} {d}");
        }
    }
}
