//! Java: com/megacrit/cardcrawl/powers/WeakPower.java

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::characters::abstract_player::has_relic;
use crate::cov;
use crate::coverage::Cov;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::{PowerId, RelicId};
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `WeakPower`.
pub struct WeakPower;

/// The generated id the class registers under (`PowerId::Weakened`).
pub const ID: PowerId = PowerId::Weakened;

crate::java_fields! {
    /// J:powers/WeakPower.java:16
    pub struct Fields {
        just_applied: bool = "justApplied",
    }
}

/// `new WeakPower(owner, amount, isSourceMonster)` (:19-33). Unlike VulnerablePower (whose
/// constructor also reads `turnHasEnded`), `justApplied` is just `isSourceMonster` (:26-28).
pub fn new(owner: Creature, amount: i32, is_source_monster: bool) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p.data = PowerData::Weakened(Fields {
        just_applied: is_source_monster,
    });
    p.ty = PowerType::Debuff;
    p.is_turn_based = true;
    p.priority = 99;
    p
}

/// `AbstractDungeon.player.hasRelic("Paper Crane")` (the Silent's relic: weak monsters deal
/// 40% less).
fn has_paper_crane(g: &Game) -> bool {
    has_relic(g, RelicId::PaperCrane)
}

impl PowerClass for WeakPower {
    /// Ported in full (M1 plan S0a-1 item 3).
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atEndOfRound()` (:35-46).
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        if Self::f(g, p).just_applied {
            Self::f_mut(g, p).just_applied = false;
            cov!(g, Cov::WeakJustAppliedCleared);
        } else {
            let owner = g.powers[p].owner;
            if g.powers[p].amount == 0 {
                cov!(g, Cov::DebuffRemoveAtAmount0);
                let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
                add_to_bottom(g, Action::RemoveSpecificPower(a));
            } else {
                cov!(g, Cov::WeakReduced);
                let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
                add_to_bottom(g, Action::ReducePower(a));
            }
        }
    }

    /// `atDamageGive(damage, type)` (:63-70): the float literals 0.6f and 0.75f (`ldc float`,
    /// `fmul`; checked with javap).
    fn at_damage_give(g: &Game, p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        if ty == DamageType::Normal {
            if !g.powers[p].owner.is_player() && has_paper_crane(g) {
                damage * 0.6
            } else {
                damage * 0.75
            }
        } else {
            damage
        }
    }

    /// Not a Java override: WeakPower inherits AbstractPower's empty `onRemove()`
    /// (J:powers/AbstractPower.java:364). It exists to count [`Cov::WeakRemovedViaReduce`]:
    /// with M1 content Weak is removed only by the `RemoveSpecificPowerAction` a
    /// `ReducePowerAction` queues when its amount reaches the power's (J:actions/common/
    /// ReducePowerAction.java:46-53; the power's amount is still at least 1 then), or by
    /// `atEndOfRound`'s `amount == 0` branch (amount 0, [`Cov::DebuffRemoveAtAmount0`]).
    fn on_remove(g: &mut Game, p: PowerRef) {
        if g.powers[p].amount > 0 {
            cov!(g, Cov::WeakRemovedViaReduce);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/WeakPower.java; Decision 15): the constructor's fields,
    //! `atEndOfRound`'s three branches and queue position, and the dispatchers pin control
    //! flow. The damage numbers come from the jar's chains golden (`tests/it/chains_engine.rs`).

    use super::*;
    use crate::actions::Action;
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

    /// :19-33: priority 99, DEBUFF, turn-based; `justApplied` is `isSourceMonster` whatever
    /// `turnHasEnded` is (:26-28; VulnerablePower's constructor tests both).
    #[test]
    fn constructor() {
        let mut g = game();
        for ended in [false, true] {
            g.am.turn_has_ended = ended;
            for source_monster in [false, true] {
                let p = new(Creature::Player, 2, source_monster);
                assert_eq!(p.id, ID);
                assert_eq!((p.amount, p.priority), (2, 99));
                assert_eq!(p.ty, PowerType::Debuff);
                assert!(p.is_turn_based && !p.can_go_negative && !p.is_post_action_power);
                assert_eq!(
                    p.data,
                    PowerData::Weakened(Fields {
                        just_applied: source_monster
                    })
                );
            }
        }
    }

    /// :35-46, through the `atEndOfRound` dispatcher: a set `justApplied` is cleared and nothing
    /// is queued; then a `ReducePowerAction` by id (1) goes to the bottom of the queue
    /// (`addToBot`), after an action already there; at amount 0 a `RemoveSpecificPowerAction` by
    /// id, also at the bottom.
    #[test]
    fn at_end_of_round_branches() {
        let mut g = game();
        let p = g.powers.alloc(new(Creature::Player, 2, true));
        g.player.c.powers.push(p);
        // An action already queued, so the bottom and the top of the queue differ.
        add_to_bottom(&mut g, Action::cosmetic(CosmeticClass::Vfx));
        let n = g.am.actions.len();
        crate::powers::at_end_of_round(&mut g, p);
        assert_eq!(
            g.powers[p].data,
            PowerData::Weakened(Fields {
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
            }
            other => panic!("{other:?}"),
        }
    }

    /// :63-70, through the `atDamageGive` dispatcher: only NORMAL damage is scaled. The factor
    /// itself is pinned by the jar's chains golden (`tests/it/chains_engine.rs`, S0a-2).
    #[test]
    fn at_damage_give_scales_normal_damage_only() {
        let mut g = game();
        let p = g.powers.alloc(new(Creature::Player, 1, false));
        let give = |g: &Game, ty| crate::powers::at_damage_give(g, p, 10.0, ty, None).to_bits();
        for ty in [DamageType::Thorns, DamageType::HpLoss] {
            assert_eq!(give(&g, ty), 10.0f32.to_bits());
        }
        assert_ne!(give(&g, DamageType::Normal), 10.0f32.to_bits());
    }
}
