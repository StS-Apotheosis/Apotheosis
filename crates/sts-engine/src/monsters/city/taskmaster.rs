//! Java: com/megacrit/cardcrawl/monsters/city/Taskmaster.java (`SlaverBoss`, M5's first slice).
//!
//! The A3/A18 Wound counts, the A8 HP and the A18 Strength are ported literally and verified by
//! lockstep at A0 and A20 (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::strength_power;
use crate::{rng, site};

/// `Taskmaster`.
pub struct Taskmaster;

/// The generated id the class registers under (`MonsterId::SlaverBoss`).
pub const ID: MonsterId = MonsterId::SlaverBoss;

crate::java_fields! {
    /// J:monsters/city/Taskmaster.java:34
    pub struct Fields {
        wound_count: i32 = "woundCount",
    }
}

/// `SCOURING_WHIP` (:35).
pub const SCOURING_WHIP: i8 = 2;

/// `new Taskmaster(x, y)` (:37-59); the monster joins the current group. Two `monsterHpRng`
/// draws: `super(…)`'s max HP argument `monsterHpRng.random(54, 60)`, then `setHp`.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let max_health = rng!(
        g,
        MonsterHpRng.random_range(54, 60),
        site!("Taskmaster#<init>")
    );
    let ai = MonsterAi::SlaverBoss(Fields { wound_count: 0 });
    g.mons.push_new(r, ID, max_health, x, ai);
    g.mons.get_mut(r).ty = EnemyType::Elite;
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 57, 64);
    } else {
        abstract_monster::set_hp(g, r, 54, 60);
    }
    let wound_count = if g.ascension_level >= 18 {
        3
    } else if g.ascension_level >= 3 {
        2
    } else {
        1
    };
    Taskmaster::f_mut(g, r).wound_count = wound_count;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), 4));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), 7));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

/// `playSfx()` (:83-90): `MathUtils.random(1)` (unseeded) picks the sound key only; one
/// SFXAction either way.
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

impl MonsterClass for Taskmaster {
    /// Everything the class creates (Wound through MakeTempCardInDiscardAction, StrengthPower,
    /// DamageAction, ApplyPowerAction, SFXAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("SCOURING_WHIP", SCOURING_WHIP)];

    /// The A0 `getMove` leaves, in source order (:79-81): always SCOURING_WHIP.
    const AI_LEAVES: &'static [&'static str] = &["SCOURING_WHIP"];

    /// Audited (`crate::move_dist`, "Auditing a class"): one move, set by `getMove` alone, which
    /// reads nothing; `takeTurn` always queues the roll: the default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:62-76). SCOURING_WHIP: `playSfx()`, the slow-attack animation, the
    /// DamageAction with `damage.get(1)`, `woundCount` Wounds into the discard pile (one
    /// MakeTempCardInDiscardAction, its template built here), at A18 Strength 1 for itself;
    /// then it falls through to `default`: the RollMoveAction. Any other move queues only the
    /// RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        if g.mons.get(m).next_move == SCOURING_WHIP {
            play_sfx(g);
            add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
            let a = DamageAction::new(
                g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx: 1 },
            );
            add_to_bottom(g, Action::Damage(a));
            let tmpl = abstract_card::make_copy(CardId::Wound, &mut g.ids);
            let c = g.cards.push(tmpl);
            let n = Self::f(g, m).wound_count;
            add_to_bottom(
                g,
                Action::MakeTempCardInDiscard(MakeTempCardInDiscardAction::new(c, n)),
            );
            if g.ascension_level >= 18 {
                let p = strength_power::new(me, 1);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
            }
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:79-81): `setMove(2, ATTACK_DEBUFF, 7)`, the literal 7.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        abstract_monster::set_move_dmg(g, m, SCOURING_WHIP, Intent::AttackDebuff, 7);
    }

    /// `die()` (:102-105): `super.die()`, then `playDeathSfx()` (an unseeded `MathUtils.random(1)`
    /// picking a sound): cosmetic.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:monsters/city/Taskmaster.java:37-59; MonsterHelper.java:422-423): the
    /// Slavers are Blue, Taskmaster, Red in that order; the Taskmaster's A3/A8/A18 values.
    #[test]
    fn encounter_and_constructor() {
        for (asc, hp, wounds) in [
            (0, 54..=60, 1),
            (3, 54..=60, 2),
            (8, 57..=64, 2),
            (18, 57..=64, 3),
        ] {
            let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Slavers);
            spec.ascension = asc;
            let g = start_combat(&spec, TraceOpts::NONE).unwrap();
            let ids: Vec<MonsterId> = g.mons.list.iter().map(|m| m.id).collect();
            assert_eq!(
                ids,
                [
                    MonsterId::SlaverBlue,
                    MonsterId::SlaverBoss,
                    MonsterId::SlaverRed
                ]
            );
            let r = g.mons.list[1].r;
            let mo = g.mons.get(r);
            assert_eq!(mo.ty, EnemyType::Elite);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!((mo.damage[0].base, mo.damage[1].base), (4, 7));
            assert_eq!(Taskmaster::f(&g, r).wound_count, wounds, "A{asc}");
        }
    }

    /// :38-44: two `monsterHpRng` draws, `super(…)`'s max HP argument `random(54, 60)` and then
    /// `setHp`'s; the second sets the HP.
    #[test]
    fn the_constructor_draws_monster_hp_twice() {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Slavers);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let before = g.rng.monster_hp;
        let r = new(&mut g, 0.0, 0.0);
        assert_eq!(g.rng.monster_hp.counter, before.counter + 2);
        let mut replay = before;
        replay.random_range(54, 60);
        let hp = replay.random_range(54, 60);
        let mo = g.mons.get(r);
        assert_eq!((mo.c.hp, mo.c.max_hp), (hp, hp));
    }
}
