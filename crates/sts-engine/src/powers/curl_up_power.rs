//! Java: com/megacrit/cardcrawl/powers/CurlUpPower.java

use crate::actions::Action;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::DamageInfo;
use crate::cov;
use crate::coverage::Cov;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `CurlUpPower`.
pub struct CurlUpPower;

/// The generated id the class registers under (`PowerId::CurlUp`).
pub const ID: PowerId = PowerId::CurlUp;

crate::java_fields! {
    /// J:powers/CurlUpPower.java:17
    pub struct Fields {
        triggered: bool = "triggered",
    }
}

/// `new CurlUpPower(owner, amount)` (:19-26); `triggered` starts false (:17).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // description, loadRegion: text and images only
    p.data = PowerData::CurlUp(Fields { triggered: false });
    p
}

impl PowerClass for CurlUpPower {
    /// Ported in full (track TL).
    const PORTED: bool = true;
    type Fields = Fields;

    /// `onAttacked(info, damageAmount)` (:28-39). `damageAmount` is what is left after block, and
    /// `owner.currentHealth` is read before `damage()` subtracts it (the hook runs at
    /// J:monsters/AbstractMonster.java:664-666, the HP loss at :679). On a trigger the three actions
    /// go to the bottom of the queue, in order: `ChangeState("CLOSED")`, `GainBlock(amount)`, then
    /// `RemoveSpecificPower("Curl Up")` by id. Returns `damageAmount` unchanged.
    fn on_attacked(g: &mut Game, p: PowerRef, info: &DamageInfo, damage_amount: i32) -> i32 {
        let owner = g.powers[p].owner;
        if !Self::f(g, p).triggered
            && damage_amount < g.core(owner).hp
            && damage_amount > 0
            && info.owner.is_some()
            && info.ty == DamageType::Normal
        {
            // flash(): cosmetic
            Self::f_mut(g, p).triggered = true;
            cov!(g, Cov::CurlUpTriggered);
            // `(AbstractMonster) this.owner`: Java's cast throws for the player; only monsters (the
            // Louses) get Curl Up.
            let Creature::Monster(m) = owner else {
                unreachable!("CurlUpPower on the player: the (AbstractMonster) cast throws")
            };
            add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "CLOSED")));
            let amount = g.powers[p].amount;
            let b = GainBlockAction::new(Some(owner), Some(owner), amount);
            add_to_bottom(g, Action::GainBlock(b));
            let r = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(r));
        } else {
            observe_miss(g, p, owner, info, damage_amount);
        }
        damage_amount
    }
}

/// Coverage of a hit that does not fire Curl Up, by the first test of `:30`'s `&&` chain that
/// fails (observation only). The exact-lethal key is the `<` boundary: every other test passes,
/// `damageAmount == currentHealth`, and another monster is still alive, so the combat goes on
/// and the queue is not cleared.
fn observe_miss(g: &mut Game, p: PowerRef, owner: Creature, info: &DamageInfo, dmg: i32) {
    if !crate::coverage::COMPILED {
        return;
    }
    let hp = g.core(owner).hp;
    if CurlUpPower::f(g, p).triggered {
        cov!(g, Cov::CurlUpAlreadyTriggered);
    } else if dmg >= hp {
        let others_alive = g
            .mons
            .list
            .iter()
            .any(|mo| Creature::Monster(mo.r) != owner && !mo.c.is_dying && !mo.c.is_escaping);
        if dmg == hp
            && dmg > 0
            && info.owner.is_some()
            && info.ty == DamageType::Normal
            && others_alive
        {
            cov!(g, Cov::CurlUpExactLethalNonLast);
        }
    } else if dmg <= 0 {
        cov!(g, Cov::CurlUpZeroDamage);
    } else {
        cov!(g, Cov::CurlUpNonNormalOrNoOwner);
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/CurlUpPower.java; Decision 15): the constructor, and each test of
    //! `onAttacked`'s `&&` chain (:30) through the dispatcher. The branches M1 content reaches
    //! (the trigger, `damageAmount == currentHealth`) are pinned against the jar by the TL
    //! fixtures (`tests/fixtures/tl/`); zero damage, a second hit and non-NORMAL or ownerless
    //! damage are unreachable in M1 (U keys `CurlUpZeroDamage`, `CurlUpAlreadyTriggered`,
    //! `CurlUpNonNormalOrNoOwner`), and so is a hit on a louse below its max HP (no key), so
    //! these tests are their only pins until M2.

    use super::*;
    use crate::actions::cosmetic::CosmeticClass;
    use crate::generated::enums::PowerType;
    use crate::generated::ids::EncounterId;
    use crate::monsters::MonRef;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:powers/CurlUpPower.java:17-26; Decision 15): the amount given, `triggered`
    /// false, and the base's BUFF, priority and flags.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(0));
        let p = new(owner, 4);
        assert_eq!((p.id, p.owner, p.amount, p.priority), (ID, owner, 4, 5));
        assert_eq!(p.ty, PowerType::Buff);
        assert!(!p.is_turn_based && !p.can_go_negative && !p.is_post_action_power);
        assert_eq!(p.data, PowerData::CurlUp(Fields { triggered: false }));
    }

    /// A combat against 2 Louse at its first decision, with a Curl Up power object of `amount`
    /// owned by the first Louse (not in its list: the hook is called directly), an action
    /// already queued (so the bottom and the top differ), and the first Louse at `hp`.
    fn setup(amount: i32, hp: i32) -> (Game, PowerRef, Creature) {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Louse2);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(
            crate::settle::run_until_decision(&mut g),
            crate::settle::Decision::CombatTurn
        );
        let owner = Creature::Monster(g.mons.list[0].r);
        g.core_mut(owner).hp = hp;
        let p = g.powers.alloc(new(owner, amount));
        add_to_bottom(&mut g, Action::cosmetic(CosmeticClass::Vfx));
        (g, p, owner)
    }

    fn hit(ty: DamageType, owner: Option<Creature>) -> DamageInfo {
        DamageInfo::new(owner, 6, ty)
    }

    /// :30-36: a NORMAL hit with an owner, `0 < damageAmount < currentHealth`, sets `triggered`
    /// and queues ChangeState("CLOSED"), GainBlock(owner, owner, amount), Remove("Curl Up") by
    /// id, in that order at the bottom; the return value is `damageAmount`.
    #[test]
    fn a_hit_below_current_health_triggers() {
        let (mut g, p, owner) = setup(7, 12);
        let n = g.am.actions.len();
        let info = hit(DamageType::Normal, Some(Creature::Player));
        assert_eq!(crate::powers::on_attacked(&mut g, p, &info, 11), 11);
        assert_eq!(
            g.powers[p].data,
            PowerData::CurlUp(Fields { triggered: true })
        );
        assert_eq!(g.am.actions.len(), n + 3);
        assert!(g.am.actions[n - 1].is_cosmetic());
        let Creature::Monster(m) = owner else {
            unreachable!()
        };
        match &g.am.actions[n] {
            Action::ChangeState(a) => assert_eq!((a.m, a.state_name), (m, "CLOSED")),
            other => panic!("{other:?}"),
        }
        match &g.am.actions[n + 1] {
            Action::GainBlock(a) => {
                assert_eq!(
                    (a.base.target, a.base.source, a.base.amount),
                    (Some(owner), Some(owner), 7)
                );
            }
            other => panic!("{other:?}"),
        }
        match &g.am.actions[n + 2] {
            Action::RemoveSpecificPower(a) => {
                assert_eq!(a.power_to_remove, Some(ID));
                assert_eq!(a.power_instance, None);
                assert_eq!((a.base.target, a.base.source), (Some(owner), Some(owner)));
            }
            other => panic!("{other:?}"),
        }
    }

    /// :30: `damageAmount < this.owner.currentHealth` is strict: a hit equal to the current HP
    /// does not trigger (the jar pins this case with fixture `tl/curl_up_exact_lethal.json`).
    #[test]
    fn a_hit_equal_to_current_health_does_not_trigger() {
        let (mut g, p, _) = setup(7, 11);
        let n = g.am.actions.len();
        let info = hit(DamageType::Normal, Some(Creature::Player));
        assert_eq!(crate::powers::on_attacked(&mut g, p, &info, 11), 11);
        assert_eq!(
            g.powers[p].data,
            PowerData::CurlUp(Fields { triggered: false })
        );
        assert_eq!(g.am.actions.len(), n);
    }

    /// Java-cited (Decision 15): :30 compares with `this.owner.currentHealth`, not `maxHealth`.
    /// Unreachable in M1: with M1 content an untriggered Curl Up's louse is always at full HP
    /// (its first damaging hit either triggers Curl Up or kills), so the jar cannot tell the two
    /// apart until THORNS or HP_LOSS damage (Flame Barrier, Combust, the Fire Potion; M2+) can
    /// lower a louse's HP before its first NORMAL hit.
    #[test]
    fn a_hit_is_compared_with_current_health_not_max_health() {
        let info = hit(DamageType::Normal, Some(Creature::Player));
        // At 8 of 15 HP: a hit of 8 does not trigger (8 < 8 is false; 8 < 15 would).
        let (mut g, p, owner) = setup(7, 8);
        g.core_mut(owner).max_hp = 15;
        let n = g.am.actions.len();
        assert_eq!(crate::powers::on_attacked(&mut g, p, &info, 8), 8);
        assert_eq!(
            g.powers[p].data,
            PowerData::CurlUp(Fields { triggered: false })
        );
        assert_eq!(g.am.actions.len(), n);
        // A hit of 7 does trigger.
        let (mut g, p, owner) = setup(7, 8);
        g.core_mut(owner).max_hp = 15;
        let n = g.am.actions.len();
        assert_eq!(crate::powers::on_attacked(&mut g, p, &info, 7), 7);
        assert_eq!(
            g.powers[p].data,
            PowerData::CurlUp(Fields { triggered: true })
        );
        assert_eq!(g.am.actions.len(), n + 3);
    }

    /// :30 `damageAmount > 0` (U key `CurlUpZeroDamage`): a fully blocked hit changes nothing.
    #[test]
    fn zero_damage_does_not_trigger() {
        let (mut g, p, _) = setup(7, 12);
        let n = g.am.actions.len();
        let info = hit(DamageType::Normal, Some(Creature::Player));
        assert_eq!(crate::powers::on_attacked(&mut g, p, &info, 0), 0);
        assert_eq!(
            g.powers[p].data,
            PowerData::CurlUp(Fields { triggered: false })
        );
        assert_eq!(g.am.actions.len(), n);
    }

    /// :30 `!this.triggered` (U key `CurlUpAlreadyTriggered`): a second qualifying hit queues
    /// nothing more.
    #[test]
    fn a_second_hit_does_not_trigger_again() {
        let (mut g, p, _) = setup(7, 12);
        let info = hit(DamageType::Normal, Some(Creature::Player));
        crate::powers::on_attacked(&mut g, p, &info, 3);
        let n = g.am.actions.len();
        assert_eq!(crate::powers::on_attacked(&mut g, p, &info, 3), 3);
        assert_eq!(
            g.powers[p].data,
            PowerData::CurlUp(Fields { triggered: true })
        );
        assert_eq!(g.am.actions.len(), n);
    }

    /// :30 `info.owner != null && info.type == NORMAL` (U key `CurlUpNonNormalOrNoOwner`):
    /// THORNS and HP_LOSS hits and an ownerless NORMAL hit do not trigger.
    #[test]
    fn non_normal_or_ownerless_damage_does_not_trigger() {
        for info in [
            hit(DamageType::Thorns, Some(Creature::Player)),
            hit(DamageType::HpLoss, Some(Creature::Player)),
            hit(DamageType::Normal, None),
        ] {
            let (mut g, p, _) = setup(7, 12);
            let n = g.am.actions.len();
            assert_eq!(crate::powers::on_attacked(&mut g, p, &info, 3), 3);
            assert_eq!(
                g.powers[p].data,
                PowerData::CurlUp(Fields { triggered: false }),
                "{info:?}"
            );
            assert_eq!(g.am.actions.len(), n, "{info:?}");
        }
    }
}
