//! Java: com/megacrit/cardcrawl/monsters/city/SphericGuardian.java (M5 track MC).
//!
//! The A2 damage and A17 Activate block are ported literally and verified by lockstep at A0 and
//! A20 (the spec's `ascension`). It has no `setHp`: its HP is the constructor's 20, so it draws
//! no `monsterHpRng`.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{artifact_power, barricade_power, frail_power};

/// `SphericGuardian`.
pub struct SphericGuardian;

/// The generated id the class registers under (`MonsterId::SphericGuardian`).
pub const ID: MonsterId = MonsterId::SphericGuardian;

crate::java_fields! {
    /// J:monsters/city/SphericGuardian.java:37-49
    pub struct Fields {
        dmg: i32 = "dmg",
        first_move: bool = "firstMove",
        second_move: bool = "secondMove",
    }
}

/// `BIG_ATTACK` (:44).
pub const BIG_ATTACK: i8 = 1;
/// `INITIAL_BLOCK_GAIN` (:45).
pub const INITIAL_BLOCK_GAIN: i8 = 2;
/// `BLOCK_ATTACK` (:46).
pub const BLOCK_ATTACK: i8 = 3;
/// `FRAIL_ATTACK` (:47).
pub const FRAIL_ATTACK: i8 = 4;

const LEAF_FIRST_MOVE_ACTIVATE: usize = 0;
const LEAF_SECOND_MOVE_FRAIL_ATTACK: usize = 1;
const LEAF_BLOCK_ATTACK_AFTER_SLAM: usize = 2;
const LEAF_SLAM: usize = 3;

/// `new SphericGuardian()` (:51-53): `this(0.0F, 0.0F)`.
pub fn new(g: &mut Game) -> MonRef {
    new_2(g, 0.0, 0.0)
}

/// `new SphericGuardian(x, y)` (:55-70); the monster joins the current group. `super(…, 20,
/// …)` and no `setHp`: no `monsterHpRng` draw.
pub fn new_2(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:48-49) run after `super(...)`, before the body: `firstMove` and
    // `secondMove` true; `dmg` has none.
    let ai = MonsterAi::SphericGuardian(Fields {
        dmg: 0,
        first_move: true,
        second_move: true,
    });
    g.mons.push_new(r, ID, 20, x, ai);
    let dmg = if g.ascension_level >= 2 { 11 } else { 10 };
    SphericGuardian::f_mut(g, r).dmg = dmg;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), dmg));
    // loadAnimation, the Idle track's MathUtils.random() time, the mixes and time scale: cosmetic
    r
}

/// The SFXAction whose key an unseeded `MathUtils.randomBoolean()` picks (:98-102, :160-164):
/// one SFXAction either way.
fn detect_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

impl MonsterClass for SphericGuardian {
    /// Everything the class creates (BarricadePower, ArtifactPower, FrailPower,
    /// ApplyPowerAction, GainBlockAction, DamageAction, ChangeStateAction, SFXAction,
    /// RollMoveAction, the Wait and attack-animation placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("BIG_ATTACK", BIG_ATTACK),
        ("INITIAL_BLOCK_GAIN", INITIAL_BLOCK_GAIN),
        ("BLOCK_ATTACK", BLOCK_ATTACK),
        ("FRAIL_ATTACK", FRAIL_ATTACK),
    ];

    /// The A0 `getMove` leaves, in source order (:141-155).
    const AI_LEAVES: &'static [&'static str] = &[
        "first_move_activate",
        "second_move_frail_attack",
        "block_attack_after_slam",
        "slam",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move and never reads its roll: a fixed sequence over `firstMove`, `secondMove` (both
    /// written only there) and `lastMove`, so every belief is certain. `takeTurn` changes no
    /// field it reads and always queues the roll: the default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:73-77): Barricade (the three-argument form: stack amount = the
    /// power's -1), Artifact 3 (stack amount 3), then 40 Block, each at the bottom.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = barricade_power::new(me);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
        let p = artifact_power::new(me, 3);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
        add_to_bottom(
            g,
            Action::GainBlock(GainBlockAction::new(Some(me), Some(me), 40)),
        );
    }

    /// `takeTurn()` (:80-118). BIG_ATTACK (Slam): the "ATTACK" state, a Wait, two
    /// DamageActions with `damage.get(0)` (the first's `superFast` only skips a wait FAST_MODE
    /// skips). INITIAL_BLOCK_GAIN (Activate): 25 Block (35 at A17), a Wait and the SFXAction.
    /// BLOCK_ATTACK (Harden): 15 Block, the fast attack and a DamageAction. FRAIL_ATTACK: the
    /// slow attack, a DamageAction and Frail 5. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let hit = |g: &mut Game| {
            let a = DamageAction::new(
                g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx: 0 },
            );
            add_to_bottom(g, Action::Damage(a));
        };
        match g.mons.get(m).next_move {
            BIG_ATTACK => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                // WaitAction(0.4F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                hit(g);
                hit(g);
            }
            INITIAL_BLOCK_GAIN => {
                let amount = if g.ascension_level >= 17 { 35 } else { 25 };
                add_to_bottom(
                    g,
                    Action::GainBlock(GainBlockAction::new(Some(me), Some(me), amount)),
                );
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                detect_sfx(g);
            }
            BLOCK_ATTACK => {
                add_to_bottom(
                    g,
                    Action::GainBlock(GainBlockAction::new(Some(me), Some(me), 15)),
                );
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
                hit(g);
            }
            FRAIL_ATTACK => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                hit(g);
                let p = frail_power::new(Creature::Player, 5, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 5);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(key)` (:121-128): "ATTACK" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:131-138): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `getMove(num)` (:141-155): Activate, then the Frail attack, then Slam and Harden in turn
    /// (`num` is drawn by `rollMove` and unused).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        let base = g.mons.get(m).damage[0].base;
        if Self::f(g, m).first_move {
            Self::f_mut(g, m).first_move = false;
            cov_leaf!(g, ID, LEAF_FIRST_MOVE_ACTIVATE);
            abstract_monster::set_move_named(g, m, INITIAL_BLOCK_GAIN, Intent::Defend);
        } else if Self::f(g, m).second_move {
            Self::f_mut(g, m).second_move = false;
            cov_leaf!(g, ID, LEAF_SECOND_MOVE_FRAIL_ATTACK);
            abstract_monster::set_move_dmg(g, m, FRAIL_ATTACK, Intent::AttackDebuff, base);
        } else if abstract_monster::last_move(g, m, BIG_ATTACK) {
            cov_leaf!(g, ID, LEAF_BLOCK_ATTACK_AFTER_SLAM);
            abstract_monster::set_move_dmg(g, m, BLOCK_ATTACK, Intent::AttackDefend, base);
        } else {
            cov_leaf!(g, ID, LEAF_SLAM);
            abstract_monster::set_move(g, m, BIG_ATTACK, Intent::Attack, base, 2, true);
        }
    }

    /// `die()` (:158-165): `super.die()`, then the SFXAction (its key from an unseeded
    /// `MathUtils.randomBoolean()`) at the bottom.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        detect_sfx(g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature::has_power;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Spheric Guardian combat at its first decision (the pre-battle actions have run).
    fn sphere(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::SphericGuardian);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// Java-cited (J:monsters/city/SphericGuardian.java:55-77): 20 HP at every ascension, no
    /// `monsterHpRng` draw; 10 damage (11 from A2); Barricade, Artifact 3 and 40 Block before
    /// the first decision; the first move is Activate.
    #[test]
    fn constructor_and_pre_battle() {
        for (asc, dmg) in [(0, 10), (2, 11), (20, 11)] {
            let (g, r) = sphere(asc);
            let mo = g.mons.get(r);
            assert_eq!((mo.c.hp, mo.c.max_hp, mo.c.block), (20, 20, 40));
            assert_eq!(mo.damage[0].base, dmg);
            let me = Creature::Monster(r);
            assert!(has_power(&g, me, PowerId::Barricade));
            assert!(has_power(&g, me, PowerId::Artifact));
            assert_eq!(mo.next_move, INITIAL_BLOCK_GAIN);
        }
    }

    /// The constructor draws no `monsterHpRng`.
    #[test]
    fn the_constructor_draws_no_monster_hp() {
        let (mut g, _) = sphere(0);
        let before = g.rng.monster_hp.counter;
        new(&mut g);
        assert_eq!(g.rng.monster_hp.counter, before);
    }

    /// :141-155: Activate, the Frail attack, then Slam (2 hits) and Harden alternating.
    #[test]
    fn get_move_sequence() {
        let (mut g, m) = sphere(0);
        SphericGuardian::get_move(&mut g, m, 0);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, FRAIL_ATTACK);
        SphericGuardian::get_move(&mut g, m, 0);
        let mv = g.mons.get(m).move_.unwrap();
        assert_eq!(
            (mv.next_move, mv.multiplier, mv.is_multi_damage),
            (BIG_ATTACK, 2, true)
        );
        SphericGuardian::get_move(&mut g, m, 0);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, BLOCK_ATTACK);
        SphericGuardian::get_move(&mut g, m, 0);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, BIG_ATTACK);
    }
}
