//! Java: com/megacrit/cardcrawl/powers/FrailPower.java

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::CardRef;
use crate::cov;
use crate::coverage::Cov;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `FrailPower`.
pub struct FrailPower;

/// The generated id the class registers under (`PowerId::Frail`).
pub const ID: PowerId = PowerId::Frail;

crate::java_fields! {
    /// J:powers/FrailPower.java:14
    pub struct Fields {
        just_applied: bool = "justApplied",
    }
}

/// `new FrailPower(owner, amount, isSourceMonster)` (:16-30). Like WeakPower's (and unlike
/// VulnerablePower's), `justApplied` is `isSourceMonster` alone (:24-26).
pub fn new(owner: Creature, amount: i32, is_source_monster: bool) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    p.priority = 10;
    // updateDescription, loadRegion: text and images only
    p.data = PowerData::Frail(Fields {
        just_applied: is_source_monster,
    });
    p.ty = PowerType::Debuff;
    p.is_turn_based = true;
    p
}

impl PowerClass for FrailPower {
    /// Ported in full (track TB, TB-1).
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atEndOfRound()` (:32-43): WeakPower's shape with the id "Frail".
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        if Self::f(g, p).just_applied {
            Self::f_mut(g, p).just_applied = false;
            cov!(g, Cov::FrailJustAppliedCleared);
        } else {
            let owner = g.powers[p].owner;
            if g.powers[p].amount == 0 {
                cov!(g, Cov::DebuffRemoveAtAmount0);
                let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
                add_to_bottom(g, Action::RemoveSpecificPower(a));
            } else {
                cov!(g, Cov::FrailReduced);
                let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
                add_to_bottom(g, Action::ReducePower(a));
            }
        }
    }

    /// `modifyBlock(blockAmount)` (:54-57): the float literal 0.75F (`ldc float`, `fmul`; checked
    /// with javap). Every block card the player plays goes through it, whatever the card.
    fn modify_block(_g: &Game, _p: PowerRef, block: f32, _card: CardRef) -> f32 {
        block * 0.75
    }

    /// Not a Java override: FrailPower inherits AbstractPower's empty `onRemove()`
    /// (J:powers/AbstractPower.java:364). It exists to count [`Cov::FrailRemovedViaReduce`], as
    /// for Weak (`weak_power`): with M1 content a removal with the amount still
    /// positive is the `RemoveSpecificPowerAction` a `ReducePowerAction` queued when its amount
    /// reached the power's (J:actions/common/ReducePowerAction.java:46-53); `atEndOfRound`'s
    /// `amount == 0` removal has amount 0.
    fn on_remove(g: &mut Game, p: PowerRef) {
        if g.powers[p].amount > 0 {
            cov!(g, Cov::FrailRemovedViaReduce);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/FrailPower.java; Decision 15): the constructor's fields,
    //! `atEndOfRound`'s three branches and queue position, and the `modifyBlock` dispatcher
    //! pin control flow. The block numbers come from the jar (the chains golden's `block`
    //! records, tests/it/chains_engine.rs, and TB's fixtures).

    use super::*;
    use crate::actions::cosmetic::CosmeticClass;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(
            crate::settle::run_until_decision(&mut g),
            crate::settle::Decision::CombatTurn
        );
        g
    }

    /// :16-30: priority 10, DEBUFF, turn-based; `justApplied` is `isSourceMonster` alone
    /// (no `turnHasEnded` test).
    #[test]
    fn constructor() {
        let mut g = game();
        for ended in [false, true] {
            g.am.turn_has_ended = ended;
            for source_monster in [false, true] {
                let p = new(Creature::Player, 2, source_monster);
                assert_eq!(
                    (p.id, p.owner, p.amount, p.priority),
                    (ID, Creature::Player, 2, 10)
                );
                assert_eq!(p.ty, PowerType::Debuff);
                assert!(p.is_turn_based && !p.can_go_negative && !p.is_post_action_power);
                assert_eq!(
                    p.data,
                    PowerData::Frail(Fields {
                        just_applied: source_monster
                    })
                );
            }
        }
    }

    /// :32-43, through the `atEndOfRound` dispatcher: a set `justApplied` is cleared and nothing
    /// is queued; then a `ReducePowerAction` by id "Frail" (1) at the bottom of the queue
    /// (`addToBot`), after an action already there; at amount 0 a `RemoveSpecificPowerAction` by
    /// id, also at the bottom.
    #[test]
    fn at_end_of_round_branches() {
        let mut g = game();
        let p = g.powers.alloc(new(Creature::Player, 2, true));
        g.player.c.powers.push(p);
        add_to_bottom(&mut g, Action::cosmetic(CosmeticClass::Vfx));
        let n = g.am.actions.len();
        crate::powers::at_end_of_round(&mut g, p);
        assert_eq!(
            g.powers[p].data,
            PowerData::Frail(Fields {
                just_applied: false
            })
        );
        assert_eq!(g.am.actions.len(), n);
        crate::powers::at_end_of_round(&mut g, p);
        assert_eq!(g.am.actions.len(), n + 1);
        assert!(g.am.actions.front().is_some_and(Action::is_cosmetic));
        match g.am.actions.back() {
            Some(Action::ReducePower(a)) => {
                assert_eq!(a.power_id, Some(ID));
                assert_eq!(a.power_instance, None);
                assert_eq!(a.base.amount, 1);
                assert_eq!(a.base.target, Some(Creature::Player));
                assert_eq!(a.base.source, Some(Creature::Player));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(g.powers[p].amount, 2);
        g.powers[p].amount = 0;
        crate::powers::at_end_of_round(&mut g, p);
        assert_eq!(g.am.actions.len(), n + 2);
        assert!(matches!(g.am.actions[n], Action::ReducePower(_)));
        match g.am.actions.back() {
            Some(Action::RemoveSpecificPower(a)) => {
                assert_eq!(a.power_to_remove, Some(ID));
                assert_eq!(a.base.target, Some(Creature::Player));
                assert_eq!(a.base.source, Some(Creature::Player));
            }
            other => panic!("{other:?}"),
        }
    }

    /// :54-57, through the `modifyBlock` dispatcher: the block is scaled (the factor itself is
    /// pinned by the jar), and `modifyBlockLast` leaves it alone (Frail does not override it).
    #[test]
    fn modify_block_goes_through_the_dispatcher() {
        let mut g = game();
        let p = g.powers.alloc(new(Creature::Player, 1, false));
        let c = g.player.hand[0];
        let got = crate::powers::modify_block(&g, p, 8.0, c);
        assert_ne!(got.to_bits(), 8.0f32.to_bits());
        assert!(got < 8.0 && got > 0.0);
        assert_eq!(
            crate::powers::modify_block_last(&g, p, 8.0).to_bits(),
            8.0f32.to_bits()
        );
    }
}
