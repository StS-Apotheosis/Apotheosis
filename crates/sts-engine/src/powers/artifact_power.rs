//! Java: com/megacrit/cardcrawl/powers/ArtifactPower.java (M1 plan §5 TS-3). The negation itself
//! is `ApplyPowerAction`'s Artifact branch (J:actions/common/ApplyPowerAction.java:146-153),
//! which calls `onSpecificTrigger`.

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cov;
use crate::coverage::Cov;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `ArtifactPower`.
pub struct ArtifactPower;

/// The generated id the class registers under (`PowerId::Artifact`).
pub const ID: PowerId = PowerId::Artifact;

/// `new ArtifactPower(owner, amount)` (:15-23).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Buff;
    p
}

impl PowerClass for ArtifactPower {
    /// The power and ApplyPowerAction's branch are ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onSpecificTrigger()` (:25-32): both branches `addToTop`, by id. The `amount <= 0` branch is
    /// unreachable with M1 content (a Reduce that would take Artifact to 0 removes it instead), so
    /// [`Cov::ArtifactAmountLe0`] has status U and a java-cited test pins it.
    fn on_specific_trigger(g: &mut Game, p: PowerRef) {
        let owner = g.powers[p].owner;
        if g.powers[p].amount <= 0 {
            cov!(g, Cov::ArtifactAmountLe0);
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_top(g, Action::RemoveSpecificPower(a));
        } else {
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_top(g, Action::ReducePower(a));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::powers::PowerData;

    /// Java-cited (J:powers/ArtifactPower.java:15-23; Decision 15): the amount given, BUFF, not
    /// turn-based, the base priority.
    #[test]
    fn constructor() {
        let p = new(Creature::Player, 2);
        assert_eq!(
            (p.id, p.owner, p.amount, p.priority),
            (ID, Creature::Player, 2, 5)
        );
        assert_eq!(p.ty, PowerType::Buff);
        assert!(!p.is_turn_based && !p.can_go_negative && !p.is_post_action_power);
        assert_eq!(p.data, PowerData::None);
    }

    fn game() -> Game {
        use crate::generated::ids::EncounterId;
        use crate::spec::{CombatSpec, start_combat};
        use crate::trace::TraceOpts;
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(
            crate::settle::run_until_decision(&mut g),
            crate::settle::Decision::CombatTurn
        );
        g
    }

    /// Java-cited (J:powers/ArtifactPower.java:25-32; Decision 15), through the
    /// `onSpecificTrigger` dispatcher. `amount <= 0` (:27) queues a `RemoveSpecificPowerAction` by
    /// id "Artifact" at the **top**; that branch is unreachable with M1 content (U key
    /// `ArtifactAmountLe0`, awaiting lockstep at M2+). A positive amount queues a
    /// `ReducePowerAction` by id, amount 1, also at the top (lockstep and the TS fixtures pin that
    /// branch against the jar).
    #[test]
    fn on_specific_trigger_branches() {
        use crate::actions::Action;
        use crate::actions::cosmetic::CosmeticClass;
        use crate::actions::game_action_manager::add_to_bottom;
        for (amount, reduce) in [(0, false), (-1, false), (1, true), (2, true)] {
            let mut g = game();
            let p = g.powers.alloc(new(Creature::Player, amount));
            g.player.c.powers.push(p);
            // An action already queued, so the bottom and the top of the queue differ.
            add_to_bottom(&mut g, Action::cosmetic(CosmeticClass::Vfx));
            let n = g.am.actions.len();
            crate::powers::on_specific_trigger(&mut g, p);
            assert_eq!(g.am.actions.len(), n + 1, "amount {amount}");
            assert!(g.am.actions.back().is_some_and(Action::is_cosmetic));
            match g.am.actions.front() {
                Some(Action::ReducePower(a)) if reduce => {
                    assert_eq!(a.power_id, Some(ID));
                    assert_eq!(a.power_instance, None);
                    assert_eq!(a.base.amount, 1);
                    assert_eq!(a.base.target, Some(Creature::Player));
                    assert_eq!(a.base.source, Some(Creature::Player));
                }
                Some(Action::RemoveSpecificPower(a)) if !reduce => {
                    assert_eq!(a.power_to_remove, Some(ID));
                    assert_eq!(a.power_instance, None);
                    assert_eq!(a.base.target, Some(Creature::Player));
                    assert_eq!(a.base.source, Some(Creature::Player));
                }
                other => panic!("amount {amount}: {other:?}"),
            }
            // The hook changes no power field.
            assert_eq!(g.powers[p].amount, amount);
            #[cfg(feature = "coverage")]
            assert_eq!(
                g.coverage
                    .count(crate::coverage::Key::Cov(Cov::ArtifactAmountLe0)),
                u32::from(!reduce),
                "amount {amount}"
            );
        }
    }
}
