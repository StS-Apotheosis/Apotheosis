//! Java: com/megacrit/cardcrawl/powers/SporeCloudPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cov;
use crate::coverage::Cov;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, vulnerable_power};
use crate::rooms::abstract_room;

/// `SporeCloudPower`.
pub struct SporeCloudPower;

/// The generated id the class registers under (`PowerId::SporeCloud`).
pub const ID: PowerId = PowerId::SporeCloud;

/// `new SporeCloudPower(owner, vulnAmt)` (:15-22).
pub fn new(owner: Creature, vuln_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = vuln_amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for SporeCloudPower {
    /// Ported in full (track TL).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onDeath()` (:29-36): unless the room's battle is ending (`isBattleEnding()`, true once the
    /// dying owner was the last monster standing), `addToTop` an `ApplyPowerAction(player, null,
    /// new VulnerablePower(player, amount, true), amount)`. The Vulnerable is built first (its
    /// `justApplied` reads `turnHasEnded`), then the action; the source is null.
    fn on_death(g: &mut Game, p: PowerRef) {
        if !abstract_room::is_battle_ending(g) {
            cov!(g, Cov::SporeCloudApplied);
            // sound.play("SPORE_CLOUD_RELEASE"), flashWithoutSound(): cosmetic
            let amount = g.powers[p].amount;
            let v = vulnerable_power::new(g, Creature::Player, amount, true);
            let a = ApplyPowerAction::new(g, Some(Creature::Player), None, v, amount);
            add_to_top(g, Action::ApplyPower(a));
        } else {
            cov!(g, Cov::SporeCloudSkippedBattleEnding);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/SporeCloudPower.java; Decision 15): the constructor, and `onDeath`'s
    //! two branches through the dispatcher. Both branches are reachable in M1 (2 Fungi Beasts,
    //! The Mushroom Lair) and pinned against the jar by fixture `tl/spore_cloud.json`; these
    //! tests pin the control flow (queue position, source, the `isBattleEnding` guard).

    use super::*;
    use crate::actions::cosmetic::CosmeticClass;
    use crate::actions::game_action_manager::add_to_bottom;
    use crate::generated::enums::PowerType;
    use crate::generated::ids::EncounterId;
    use crate::monsters::MonRef;
    use crate::powers::PowerData;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:powers/SporeCloudPower.java:15-22; Decision 15): `amount = vulnAmt`, and the
    /// base's BUFF, priority and flags.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(0));
        let p = new(owner, 2);
        assert_eq!((p.id, p.owner, p.amount, p.priority), (ID, owner, 2, 5));
        assert_eq!(p.ty, PowerType::Buff);
        assert!(!p.is_turn_based && !p.can_go_negative && !p.is_post_action_power);
        assert_eq!(p.data, PowerData::None);
    }

    /// 2 Fungi Beasts at the first decision, the first one's Spore Cloud, and an action already
    /// queued (so the top and the bottom of the queue differ).
    fn setup() -> (Game, PowerRef) {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::FungiBeasts2);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(
            crate::settle::run_until_decision(&mut g),
            crate::settle::Decision::CombatTurn
        );
        let owner = Creature::Monster(g.mons.list[0].r);
        let p = crate::creature::get_power(&g, owner, ID).unwrap();
        add_to_bottom(&mut g, Action::cosmetic(CosmeticClass::Vfx));
        (g, p)
    }

    /// :31-34: with another monster alive, the Vulnerable goes to the **top** of the queue, on
    /// the player, with a null source and the power's amount as the stack amount; the
    /// VulnerablePower is monster-sourced (`true`), so its `justApplied` is `turnHasEnded`
    /// (J:powers/VulnerablePower.java:27-29). With M1 content a Fungi Beast dies only in the
    /// player's turn (`turnHasEnded` false, pinned by fixture `tl/spore_cloud.json`); the
    /// `turnHasEnded` true case pins the `isSourceMonster` argument.
    #[test]
    fn applies_vulnerable_to_the_player_at_the_top() {
        for turn_has_ended in [false, true] {
            let (mut g, p) = setup();
            g.am.turn_has_ended = turn_has_ended;
            let n = g.am.actions.len();
            let first = g.mons.list[0].r;
            g.mons.get_mut(first).c.is_dying = true;
            crate::powers::on_death(&mut g, p);
            assert_eq!(g.am.actions.len(), n + 1);
            assert!(g.am.actions.back().is_some_and(Action::is_cosmetic));
            match g.am.actions.front() {
                Some(Action::ApplyPower(a)) => {
                    assert_eq!(
                        (a.base.target, a.base.source, a.base.amount),
                        (Some(Creature::Player), None, 2)
                    );
                    assert!(!a.base.is_done);
                    let v = &g.powers[a.power_to_apply];
                    assert_eq!(
                        (v.id, v.owner, v.amount),
                        (PowerId::Vulnerable, Creature::Player, 2)
                    );
                    assert_eq!(
                        v.data,
                        PowerData::Vulnerable(crate::powers::vulnerable_power::Fields {
                            just_applied: turn_has_ended
                        })
                    );
                }
                other => panic!("{other:?}"),
            }
        }
    }

    /// :31: when the owner was the last monster standing (`areMonstersBasicallyDead()`, so
    /// `isBattleEnding()`), or the battle is over, nothing is queued.
    #[test]
    fn nothing_when_the_battle_is_ending() {
        let (mut g, p) = setup();
        let n = g.am.actions.len();
        for mo in g.mons.list.iter_mut() {
            mo.c.is_dying = true;
        }
        crate::powers::on_death(&mut g, p);
        assert_eq!(g.am.actions.len(), n);

        let (mut g, p) = setup();
        let n = g.am.actions.len();
        let first = g.mons.list[0].r;
        g.mons.get_mut(first).c.is_dying = true;
        g.room.is_battle_over = true;
        crate::powers::on_death(&mut g, p);
        assert_eq!(g.am.actions.len(), n);
    }
}
