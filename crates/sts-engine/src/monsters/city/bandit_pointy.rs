//! Java: com/megacrit/cardcrawl/monsters/city/BanditPointy.java (`BanditChild`, M5 track MC).
//!
//! The A2 damage and A7 HP are ported literally and verified by lockstep at A0 and A20 (the
//! spec's `ascension`). It always attacks twice; its next move is set by a SetMoveAction.

use crate::actions::Action;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};

/// `BanditPointy`.
pub struct BanditPointy;

/// The generated id the class registers under (`MonsterId::BanditChild`).
pub const ID: MonsterId = MonsterId::BanditChild;

crate::java_fields! {
    /// J:monsters/city/BanditPointy.java:28
    pub struct Fields {
        attack_dmg: i32 = "attackDmg",
    }
}

/// `POINTY_SPECIAL` (:29).
pub const POINTY_SPECIAL: i8 = 1;

/// `new BanditPointy(x, y)` (:31-53); the monster joins the current group. `super(…, 30, …)`;
/// `setHp(34)` at A7, else `setHp(30)`: `setHp(hp, hp)`, still one `monsterHpRng` draw.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::BanditChild(Fields { attack_dmg: 0 });
    g.mons.push_new(r, ID, 30, x, ai);
    // dialogX/Y: text position
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 34, 34);
    } else {
        abstract_monster::set_hp(g, r, 30, 30);
    }
    let dmg = if g.ascension_level >= 2 { 6 } else { 5 };
    BanditPointy::f_mut(g, r).attack_dmg = dmg;
    // `new DamageInfo(this, attackDmg, NORMAL)`: the two-argument form's type.
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), dmg));
    // loadAnimation, the Idle track's MathUtils.random() time, the mix and time scale: cosmetic
    r
}

impl MonsterClass for BanditPointy {
    /// Everything the class creates (DamageAction, SetMoveAction, ChangeStateAction, the Talk
    /// and Wait placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("POINTY_SPECIAL", POINTY_SPECIAL)];

    /// The A0 `getMove` leaves (:91-93): always POINTY_SPECIAL.
    const AI_LEAVES: &'static [&'static str] = &["POINTY_SPECIAL"];

    /// Audited (`crate::move_dist`, "Auditing a class"): one move. `getMove` sets it at the spawn
    /// and `takeTurn` sets it again by a `SetMoveAction` (no roll, no draw):
    /// [`BanditPointy::script_after`]. No trigger sets a move.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): `takeTurn()`'s set (:61), whatever the move: POINTY_SPECIAL
    /// again, two hits.
    fn script_after(g: &mut Game, m: MonRef, _a: &crate::monsters::EnemyMoveInfo) {
        let base = g.mons.get(m).damage[0].base;
        abstract_monster::set_move(g, m, POINTY_SPECIAL, Intent::Attack, base, 2, true);
    }

    /// `takeTurn()` (:56-62): the "SLASH" state, a Wait, two DamageActions with `damage.get(0)`,
    /// then POINTY_SPECIAL again (a SetMoveAction: 2 hits). No RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "SLASH")));
        // WaitAction(0.4F): FAST_MODE clamps it
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
        for _ in 0..2 {
            let a = DamageAction::new(
                g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx: 0 },
            );
            add_to_bottom(g, Action::Damage(a));
        }
        let base = g.mons.get(m).damage[0].base;
        let a = SetMoveAction::new_multi(m, POINTY_SPECIAL, Intent::Attack, base, 2, true);
        add_to_bottom(g, Action::SetMove(a));
    }

    /// `deathReact()` (:65-69): a TalkAction unless it is dead, dying, half-dead or escaping
    /// (`isDeadOrEscaped`).
    fn death_react(g: &mut Game, m: MonRef) {
        if !g.mons.get(m).is_dead_or_escaped() {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
        }
    }

    /// `changeState(key)` (:72-78): "SLASH" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:81-88): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `getMove(num)` (:91-93): `setMove(1, ATTACK, damage.get(0).base, 2, true)`.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        let base = g.mons.get(m).damage[0].base;
        abstract_monster::set_move(g, m, POINTY_SPECIAL, Intent::Attack, base, 2, true);
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/city/BanditBear.java, BanditLeader.java, BanditPointy.java;
    //! MonsterHelper.java:424-427): the Masked Bandits encounter's three constructors, their
    //! fixed move cycles and the Bear's `deathReact` round.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::monsters::city::{bandit_bear, bandit_leader};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn bandits(ascension: i32) -> Game {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::MaskedBandits);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    /// Pointy, the Leader, the Bear in that order; the A0/A2/A7/A17 values; the first moves.
    #[test]
    fn encounter_and_constructors() {
        for (asc, pointy, leader, bear) in [
            (
                0,
                (30, 5),
                ((35..=39), (15, 10), 2),
                ((38..=42), (18, 9), -2),
            ),
            (
                2,
                (30, 6),
                ((35..=39), (17, 12), 2),
                ((38..=42), (20, 10), -2),
            ),
            (
                7,
                (34, 6),
                ((37..=41), (17, 12), 2),
                ((40..=44), (20, 10), -2),
            ),
            (
                17,
                (34, 6),
                ((37..=41), (17, 12), 3),
                ((40..=44), (20, 10), -4),
            ),
        ] {
            let g = bandits(asc);
            let ids: Vec<MonsterId> = g.mons.list.iter().map(|m| m.id).collect();
            assert_eq!(
                ids,
                [
                    MonsterId::BanditChild,
                    MonsterId::BanditLeader,
                    MonsterId::BanditBear
                ]
            );
            let (p, l, b) = (&g.mons.list[0], &g.mons.list[1], &g.mons.list[2]);
            assert_eq!((p.c.max_hp, p.damage[0].base), pointy, "A{asc}");
            assert_eq!(p.next_move, POINTY_SPECIAL);
            assert!(leader.0.contains(&l.c.max_hp), "A{asc}: {}", l.c.max_hp);
            assert_eq!((l.damage[0].base, l.damage[1].base), leader.1);
            let lf = bandit_leader::BanditLeader::f(&g, l.r);
            assert_eq!(lf.weak_amount, leader.2);
            assert_eq!(l.next_move, bandit_leader::MOCK);
            assert!(bear.0.contains(&b.c.max_hp), "A{asc}: {}", b.c.max_hp);
            assert_eq!((b.damage[0].base, b.damage[1].base), bear.1);
            let bf = bandit_bear::BanditBear::f(&g, b.r);
            assert_eq!(bf.con_reduction, bear.2);
            assert_eq!(b.next_move, bandit_bear::BEAR_HUG);
        }
    }

    /// J:monsters/city/BanditBear.java:122-130: the Bear's death makes each other monster
    /// neither dead nor dying react (a TalkAction each while it is not dead or escaped).
    #[test]
    fn the_bears_death_makes_the_others_react() {
        let mut g = bandits(0);
        let bear = g.mons.list[2].r;
        let before = g.am.actions.len();
        g.mons.get_mut(bear).c.hp = 0;
        crate::monsters::die(&mut g, bear);
        assert_eq!(g.am.actions.len(), before + 2);
        // An escaping Pointy is not dead or dying, so it is asked, but says nothing.
        let mut g = bandits(0);
        let bear = g.mons.list[2].r;
        g.mons.list[0].c.is_escaping = true;
        let before = g.am.actions.len();
        g.mons.get_mut(bear).c.hp = 0;
        crate::monsters::die(&mut g, bear);
        assert_eq!(g.am.actions.len(), before + 1);
    }
}
