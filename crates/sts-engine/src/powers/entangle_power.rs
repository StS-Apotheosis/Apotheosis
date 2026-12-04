//! Java: com/megacrit/cardcrawl/powers/EntanglePower.java (M1 plan §5 TS-2). Its effect on play
//! (an Entangled player cannot play attacks) is `AbstractCard.hasEnoughEnergy`'s
//! (`cards::abstract_card::has_enough_energy`); `playApplyPowerSfx` is a sound.

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cov;
use crate::coverage::Cov;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `EntanglePower`.
pub struct EntanglePower;

/// The generated id the class registers under (`PowerId::Entangled`).
pub const ID: PowerId = PowerId::Entangled;

/// `new EntanglePower(owner)` (:12-21).
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = 1;
    // updateDescription, loadRegion: text and images only
    p.is_turn_based = true;
    p.ty = PowerType::Debuff;
    p
}

impl PowerClass for EntanglePower {
    /// Ported in full (track TS).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(isPlayer)` (:33-38): at the player's end of turn the removal (by id) goes to the
    /// bottom of the queue.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, is_player: bool) {
        if is_player {
            cov!(g, Cov::EntangledRemoved);
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(a));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::powers::PowerData;

    /// Java-cited (J:powers/EntanglePower.java:12-21; Decision 15): amount 1, DEBUFF, turn-based,
    /// the base priority.
    #[test]
    fn constructor() {
        let p = new(Creature::Player);
        assert_eq!(
            (p.id, p.owner, p.amount, p.priority),
            (ID, Creature::Player, 1, 5)
        );
        assert_eq!(p.ty, PowerType::Debuff);
        assert!(p.is_turn_based && !p.can_go_negative && !p.is_post_action_power);
        assert_eq!(p.data, PowerData::None);
    }

    /// Java-cited (J:powers/EntanglePower.java:33-38; Decision 15), through the `atEndOfTurn`
    /// dispatcher: `isPlayer` queues a `RemoveSpecificPowerAction` by id "Entangled" at the
    /// bottom; a monster's end of turn queues nothing. The `isPlayer` test is reachable in M1
    /// (Red Slaver; the TS fixture `entangled_only_attacks` pins it against the jar). The bottom
    /// is not: the player's `atEndOfTurn` runs on an empty queue in every M1 state
    /// (notes/design.md, "Found by M1's tracks"), so a bottom-vs-top slip is caught only by this
    /// test until M2's powers queue ahead of it.
    #[test]
    fn at_end_of_turn_removes_on_the_players_turn_only() {
        use crate::actions::Action;
        use crate::actions::cosmetic::CosmeticClass;
        use crate::actions::game_action_manager::add_to_bottom;
        #[cfg(feature = "coverage")]
        use crate::coverage::Key;
        use crate::generated::ids::EncounterId;
        use crate::spec::{CombatSpec, start_combat};
        use crate::trace::TraceOpts;
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        crate::settle::run_until_decision(&mut g);
        let p = g.powers.alloc(new(Creature::Player));
        g.player.c.powers.push(p);
        add_to_bottom(&mut g, Action::cosmetic(CosmeticClass::Vfx));
        let n = g.am.actions.len();
        crate::powers::at_end_of_turn(&mut g, p, false);
        assert_eq!(g.am.actions.len(), n);
        #[cfg(feature = "coverage")]
        assert_eq!(g.coverage.count(Key::Cov(Cov::EntangledRemoved)), 0);
        crate::powers::at_end_of_turn(&mut g, p, true);
        assert_eq!(g.am.actions.len(), n + 1);
        #[cfg(feature = "coverage")]
        assert_eq!(g.coverage.count(Key::Cov(Cov::EntangledRemoved)), 1);
        assert!(g.am.actions.front().is_some_and(Action::is_cosmetic));
        match g.am.actions.back() {
            Some(Action::RemoveSpecificPower(a)) => {
                assert_eq!(a.power_to_remove, Some(ID));
                assert_eq!(a.power_instance, None);
                assert_eq!(a.base.target, Some(Creature::Player));
                assert_eq!(a.base.source, Some(Creature::Player));
            }
            other => panic!("{other:?}"),
        }
    }
}
