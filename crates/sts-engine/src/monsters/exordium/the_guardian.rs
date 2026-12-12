//! Java: com/megacrit/cardcrawl/monsters/exordium/TheGuardian.java
//!
//! A0 and the A4/A9/A19 branches are verified by lockstep at every level (the spec's `ascension`,
//! since 2026-10-01).
//!
//! The mode switch: in offensive mode (`isOpen`) every HP loss counts into `dmgTaken` and is
//! taken off the Mode Shift power's amount ([`TheGuardian::damage`]); at `dmgThreshold` a
//! ChangeStateAction "Defensive Mode" is queued, which removes Mode Shift, gains 20 block, raises
//! the threshold by 10 and replaces the next move with CLOSE_UP. TWIN_SLAM's "Offensive Mode"
//! applies a new Mode Shift, resets `dmgTaken` through "Reset Threshold" and drops the block left
//! over through LoseBlockAction. Except at `init()`, every move is set in `takeTurn` or
//! `changeState` (there is no RollMoveAction).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::lose_block_action::LoseBlockAction;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::{MonsterId, PowerId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{mode_shift_power, sharp_hide_power, vulnerable_power, weak_power};

/// `TheGuardian`.
pub struct TheGuardian;

/// The generated id the class registers under (`MonsterId::TheGuardian`).
pub const ID: MonsterId = MonsterId::TheGuardian;

crate::java_fields! {
    /// J:monsters/exordium/TheGuardian.java:49-66
    pub struct Fields {
        dmg_threshold: i32 = "dmgThreshold",
        dmg_threshold_increase: i32 = "dmgThresholdIncrease",
        dmg_taken: i32 = "dmgTaken",
        fierce_bash_damage: i32 = "fierceBashDamage",
        whirlwind_damage: i32 = "whirlwindDamage",
        twin_slam_damage: i32 = "twinSlamDamage",
        roll_damage: i32 = "rollDamage",
        whirlwind_count: i32 = "whirlwindCount",
        defensive_block: i32 = "DEFENSIVE_BLOCK",
        block_amount: i32 = "blockAmount",
        thorns_damage: i32 = "thornsDamage",
        vent_debuff: i32 = "VENT_DEBUFF",
        is_open: bool = "isOpen",
        close_up_triggered: bool = "closeUpTriggered",
    }
}

/// `CLOSE_UP` (:67).
pub const CLOSE_UP: i8 = 1;
/// `FIERCE_BASH` (:68).
pub const FIERCE_BASH: i8 = 2;
/// `ROLL_ATTACK` (:69).
pub const ROLL_ATTACK: i8 = 3;
/// `TWIN_SLAM` (:70).
pub const TWIN_SLAM: i8 = 4;
/// `WHIRLWIND` (:71).
pub const WHIRLWIND: i8 = 5;
/// `CHARGE_UP` (:72).
pub const CHARGE_UP: i8 = 6;
/// `VENT_STEAM` (:73).
pub const VENT_STEAM: i8 = 7;

const LEAF_OPEN_CHARGE_UP: usize = 0;
const LEAF_CLOSED_ROLL_ATTACK: usize = 1;

/// `new TheGuardian()` (:81-111); the monster joins the current group.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:49-66) run after `super(...)`, before the body;
    // `dmgThreshold`, `dmgTaken`, `fierceBashDamage` and `rollDamage` have none.
    let ai = MonsterAi::TheGuardian(Fields {
        dmg_threshold: 0,
        dmg_threshold_increase: 10,
        dmg_taken: 0,
        fierce_bash_damage: 0,
        whirlwind_damage: 5,
        twin_slam_damage: 8,
        roll_damage: 0,
        whirlwind_count: 4,
        defensive_block: 20,
        block_amount: 9,
        thorns_damage: 3,
        vent_debuff: 2,
        is_open: true,
        close_up_triggered: false,
    });
    // super(NAME, "TheGuardian", 240, 0.0F, 95.0F, 440.0F, 350.0F, null, -50.0F, -100.0F)
    g.mons.push_new(r, ID, 240, -50.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Boss;
    // dialogX/Y: display
    // setHp(hp) = setHp(hp, hp): one monsterHpRng draw either way.
    let dmg_threshold = if g.ascension_level >= 19 {
        abstract_monster::set_hp(g, r, 250, 250);
        40
    } else if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 250, 250);
        35
    } else {
        abstract_monster::set_hp(g, r, 240, 240);
        30
    };
    let (fierce_bash, roll) = if g.ascension_level >= 4 {
        (36, 10)
    } else {
        (32, 9)
    };
    let f = TheGuardian::f_mut(g, r);
    f.dmg_threshold = dmg_threshold;
    f.fierce_bash_damage = fierce_bash;
    f.roll_damage = roll;
    let (whirlwind, twin_slam) = (f.whirlwind_damage, f.twin_slam_damage);
    // damage[0] FIERCE_BASH, [1] ROLL_ATTACK, [2] WHIRLWIND, [3] TWIN_SLAM.
    let me = Some(Creature::Monster(r));
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(me, fierce_bash));
    mo.damage.push(DamageInfo::normal(me, roll));
    mo.damage.push(DamageInfo::normal(me, whirlwind));
    mo.damage.push(DamageInfo::normal(me, twin_slam));
    // loadAnimation, "idle": cosmetic
    r
}

/// `useFierceBash()` (:155-159).
fn use_fierce_bash(g: &mut Game, m: MonRef) {
    add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
    let a = DamageAction::new(
        g,
        Some(Creature::Player),
        DamageInfoRef::MonsterMove { m, idx: 0 },
    );
    add_to_bottom(g, Action::Damage(a));
    abstract_monster::set_move_named(g, m, VENT_STEAM, Intent::StrongDebuff);
}

/// `useVentSteam()` (:161-167): Weak, then Vulnerable, both `VENT_DEBUFF` and monster-sourced.
fn use_vent_steam(g: &mut Game, m: MonRef) {
    let me = Some(Creature::Monster(m));
    let p = Some(Creature::Player);
    let n = TheGuardian::f(g, m).vent_debuff;
    let w = weak_power::new(Creature::Player, n, true);
    let a = ApplyPowerAction::new(g, p, me, w, n);
    add_to_bottom(g, Action::ApplyPower(a));
    let v = vulnerable_power::new(g, Creature::Player, n, true);
    let a = ApplyPowerAction::new(g, p, me, v, n);
    add_to_bottom(g, Action::ApplyPower(a));
    set_whirlwind(g, m);
}

/// `useCloseUp()` (:169-178): Sharp Hide (`thornsDamage`, +1 at A19) through the three-argument
/// ApplyPowerAction (its stack amount is the power's amount).
fn use_close_up(g: &mut Game, m: MonRef) {
    let me = Creature::Monster(m);
    add_to_bottom(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
    let thorns = TheGuardian::f(g, m).thorns_damage;
    let amount = if g.ascension_level >= 19 {
        thorns + 1
    } else {
        thorns
    };
    let p = sharp_hide_power::new(me, amount);
    let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
    add_to_bottom(g, Action::ApplyPower(a));
    let base = g.mons.get(m).damage[1].base;
    abstract_monster::set_move_dmg(g, m, ROLL_ATTACK, Intent::Attack, base);
}

/// `useTwinSmash()` (:180-186): "Offensive Mode" first (its actions land behind these four).
fn use_twin_smash(g: &mut Game, m: MonRef) {
    let me = Some(Creature::Monster(m));
    add_to_bottom(
        g,
        Action::ChangeState(ChangeStateAction::new(m, "Offensive Mode")),
    );
    for _ in 0..2 {
        let a = DamageAction::new(
            g,
            Some(Creature::Player),
            DamageInfoRef::MonsterMove { m, idx: 3 },
        );
        add_to_bottom(g, Action::Damage(a));
    }
    let a = RemoveSpecificPowerAction::by_id(me, me, PowerId::SharpHide);
    add_to_bottom(g, Action::RemoveSpecificPower(a));
    set_whirlwind(g, m);
}

/// `useRollAttack()` (:188-192).
fn use_roll_attack(g: &mut Game, m: MonRef) {
    add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
    let a = DamageAction::new(
        g,
        Some(Creature::Player),
        DamageInfoRef::MonsterMove { m, idx: 1 },
    );
    add_to_bottom(g, Action::Damage(a));
    let dmg = TheGuardian::f(g, m).twin_slam_damage;
    abstract_monster::set_move(g, m, TWIN_SLAM, Intent::AttackBuff, dmg, 2, true);
}

/// `useWhirlwind()` (:194-205): `whirlwindCount` times an SFXAction, a VFXAction and a
/// `DamageAction(player, damage[2], NONE, true)` (`superFast` only skips a wait FAST_MODE skips
/// anyway).
fn use_whirlwind(g: &mut Game, m: MonRef) {
    add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
    let mut i = 0;
    while i < TheGuardian::f(g, m).whirlwind_count {
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let a = DamageAction::new(
            g,
            Some(Creature::Player),
            DamageInfoRef::MonsterMove { m, idx: 2 },
        );
        add_to_bottom(g, Action::Damage(a));
        i += 1;
    }
    set_charge_up(g, m);
}

/// `useChargeUp()` (:207-212).
fn use_charge_up(g: &mut Game, m: MonRef) {
    let me = Some(Creature::Monster(m));
    let block = TheGuardian::f(g, m).block_amount;
    add_to_bottom(g, Action::GainBlock(GainBlockAction::new(me, me, block)));
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
    add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
    let base = g.mons.get(m).damage[0].base;
    abstract_monster::set_move_dmg(g, m, FIERCE_BASH, Intent::Attack, base);
}

/// `setMove(WHIRLWIND_NAME, 5, ATTACK, whirlwindDamage, whirlwindCount, true)` (:166, :185).
fn set_whirlwind(g: &mut Game, m: MonRef) {
    let f = TheGuardian::f(g, m);
    let (dmg, count) = (f.whirlwind_damage, f.whirlwind_count);
    abstract_monster::set_move(g, m, WHIRLWIND, Intent::Attack, dmg, count, true);
}

/// `setMove(CHARGEUP_NAME, 6, DEFEND)` (:204, :217).
fn set_charge_up(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_named(g, m, CHARGE_UP, Intent::Defend);
}

impl MonsterClass for TheGuardian {
    /// Everything the class creates (ModeShiftPower, SharpHidePower, WeakPower, VulnerablePower,
    /// ApplyPowerAction, ChangeStateAction, DamageAction, GainBlockAction,
    /// RemoveSpecificPowerAction, LoseBlockAction, SFXAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("CLOSE_UP", CLOSE_UP),
        ("FIERCE_BASH", FIERCE_BASH),
        ("ROLL_ATTACK", ROLL_ATTACK),
        ("TWIN_SLAM", TWIN_SLAM),
        ("WHIRLWIND", WHIRLWIND),
        ("CHARGE_UP", CHARGE_UP),
        ("VENT_STEAM", VENT_STEAM),
    ];

    /// The A0 `getMove` leaves, in source order (:215-221). `getMove` runs only from `init()`'s
    /// `rollMove` (nothing queues a RollMoveAction for it, and no other caller reaches it in
    /// scope), while `isOpen` is still true: the second leaf is unreachable (a unit test pins
    /// it).
    const AI_LEAVES: &'static [&'static str] = &["open_CHARGE_UP", "closed_ROLL_ATTACK"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll, no
    /// draw); every later move is set by `takeTurn` itself, a fixed cycle
    /// ([`TheGuardian::script_after`]), or by the mode shift (`changeState("Defensive Mode")`:
    /// CLOSE_UP with its intent at once, a trigger the player sees).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()`'s seven `use*` methods
    /// (:155-212), with their arguments. Nothing here reads `isOpen`: a mode shift before the
    /// move executes replaces it (CLOSE_UP), which the distributions read when it has happened.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            CLOSE_UP => {
                let base = g.mons.get(m).damage[1].base;
                abstract_monster::set_move_dmg(g, m, ROLL_ATTACK, Intent::Attack, base);
            }
            FIERCE_BASH => {
                abstract_monster::set_move_named(g, m, VENT_STEAM, Intent::StrongDebuff);
            }
            ROLL_ATTACK => {
                let dmg = Self::f(g, m).twin_slam_damage;
                abstract_monster::set_move(g, m, TWIN_SLAM, Intent::AttackBuff, dmg, 2, true);
            }
            TWIN_SLAM | VENT_STEAM => set_whirlwind(g, m),
            WHIRLWIND => set_charge_up(g, m),
            CHARGE_UP => {
                let base = g.mons.get(m).damage[0].base;
                abstract_monster::set_move_dmg(g, m, FIERCE_BASH, Intent::Attack, base);
            }
            _ => {}
        }
    }

    /// `usePreBattleAction()` (:114-124): Mode Shift at `dmgThreshold` (the three-argument
    /// ApplyPowerAction), then "Reset Threshold". The music and the boss-seen flag are audio and
    /// profile.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let t = Self::f(g, m).dmg_threshold;
        let p = mode_shift_power::new(me, t);
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, t);
        add_to_bottom(g, Action::ApplyPower(a));
        add_to_bottom(
            g,
            Action::ChangeState(ChangeStateAction::new(m, "Reset Threshold")),
        );
    }

    /// `takeTurn()` (:127-153).
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            CLOSE_UP => use_close_up(g, m),
            FIERCE_BASH => use_fierce_bash(g, m),
            ROLL_ATTACK => use_roll_attack(g, m),
            TWIN_SLAM => use_twin_smash(g, m),
            WHIRLWIND => use_whirlwind(g, m),
            CHARGE_UP => use_charge_up(g, m),
            VENT_STEAM => use_vent_steam(g, m),
            // logger.info("ERROR"): logging
            _ => {}
        }
    }

    /// `getMove(num)` (:215-221).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        if Self::f(g, m).is_open {
            cov_leaf!(g, ID, LEAF_OPEN_CHARGE_UP);
            set_charge_up(g, m);
        } else {
            // Unreachable: `getMove` runs only from `init()`, while `isOpen` is true (the
            // constructor's initialiser; only "Defensive Mode" clears it). Ported as written and
            // pinned by `closed_get_move_sets_roll_attack`.
            cov_leaf!(g, ID, LEAF_CLOSED_ROLL_ATTACK);
            let base = g.mons.get(m).damage[1].base;
            abstract_monster::set_move_dmg(g, m, ROLL_ATTACK, Intent::Attack, base);
        }
    }

    /// `changeState(stateName)` (:224-259). "Defensive Mode": Mode Shift removed by id and
    /// `DEFENSIVE_BLOCK` gained (both at the bottom), the threshold raised, CLOSE_UP set with its
    /// intent at once, `isOpen` cleared. "Offensive Mode": a new Mode Shift at `dmgThreshold` and
    /// "Reset Threshold" at the bottom, then a LoseBlockAction of the block it holds now if any,
    /// `isOpen` set and `closeUpTriggered` cleared. "Reset Threshold": `dmgTaken = 0`. The sound,
    /// animations, hitbox and health bar are cosmetic.
    fn change_state(g: &mut Game, m: MonRef, state_name: &'static str) {
        let me = Creature::Monster(m);
        match state_name {
            "Defensive Mode" => {
                let a = RemoveSpecificPowerAction::by_id(Some(me), Some(me), PowerId::ModeShift);
                add_to_bottom(g, Action::RemoveSpecificPower(a));
                let block = Self::f(g, m).defensive_block;
                add_to_bottom(
                    g,
                    Action::GainBlock(GainBlockAction::new(Some(me), Some(me), block)),
                );
                let f = Self::f_mut(g, m);
                f.dmg_threshold += f.dmg_threshold_increase;
                abstract_monster::set_move_named(g, m, CLOSE_UP, Intent::Buff);
                abstract_monster::create_intent(g, m);
                Self::f_mut(g, m).is_open = false;
            }
            "Offensive Mode" => {
                let t = Self::f(g, m).dmg_threshold;
                let p = mode_shift_power::new(me, t);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, t);
                add_to_bottom(g, Action::ApplyPower(a));
                add_to_bottom(
                    g,
                    Action::ChangeState(ChangeStateAction::new(m, "Reset Threshold")),
                );
                let block = g.core(me).block;
                if block != 0 {
                    add_to_bottom(
                        g,
                        Action::LoseBlock(LoseBlockAction::new(me, Some(me), block)),
                    );
                }
                let f = Self::f_mut(g, m);
                f.is_open = true;
                f.close_up_triggered = false;
            }
            "Reset Threshold" => Self::f_mut(g, m).dmg_taken = 0,
            _ => {}
        }
    }

    /// `damage(info)` (:262-280): after `super.damage(info)`, an HP loss in offensive mode
    /// (before the switch triggered, not dying) adds to `dmgTaken` and comes off Mode Shift's
    /// amount (the power found by id, written directly); at `dmgThreshold` the count resets and a
    /// VFXAction and "Defensive Mode" go to the bottom.
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        let me = Creature::Monster(m);
        let tmp_health = g.core(me).hp;
        abstract_monster::damage(g, m, info);
        let hp = g.core(me).hp;
        let f = Self::f(g, m);
        if f.is_open && !f.close_up_triggered && tmp_health > hp && !g.core(me).is_dying {
            Self::f_mut(g, m).dmg_taken += tmp_health - hp;
            if let Some(p) = get_power(g, me, PowerId::ModeShift) {
                g.powers[p].amount -= tmp_health - hp;
                // updateDescription: text
            }
            let f = Self::f(g, m);
            if f.dmg_taken >= f.dmg_threshold {
                Self::f_mut(g, m).dmg_taken = 0;
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(
                    g,
                    Action::ChangeState(ChangeStateAction::new(m, "Defensive Mode")),
                );
                Self::f_mut(g, m).close_up_triggered = true;
            }
        }
    }

    /// `die()` (:288-295): `super.die()` and `onBossVictoryLogic()`; the shake, the rumble and
    /// the unlocks are cosmetic and profile.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        abstract_monster::on_boss_victory_logic(g, m);
    }

    // Overrides with no logic to port:
    //   render (:283-285): rendering
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/exordium/TheGuardian.java): the mode switch's counting in `damage`
    //! (:262-280) and the queues and fields of the three states (:224-259). Lockstep compares the
    //! outcome at the next decision; these pin the steps in between.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, SpecRoom, start_combat};
    use crate::trace::TraceOpts;

    fn guardian() -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::TheGuardian);
        spec.room = SpecRoom::of_encounter(EncounterId::TheGuardian);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let m = g.mons.list[0].r;
        (g, m)
    }

    fn mode_shift(g: &Game, m: MonRef) -> Option<i32> {
        get_power(g, Creature::Monster(m), PowerId::ModeShift).map(|p| g.powers[p].amount)
    }

    /// :81-124, :215-221: 240 HP, a boss, Mode Shift at the threshold after the battle start,
    /// `dmgTaken` reset, CHARGE_UP first.
    #[test]
    fn battle_start() {
        let (g, m) = guardian();
        let mo = g.mons.get(m);
        assert_eq!((mo.c.hp, mo.c.max_hp, mo.ty), (240, 240, EnemyType::Boss));
        assert_eq!((mo.next_move, mo.intent), (CHARGE_UP, Intent::Defend));
        let bases: Vec<i32> = mo.damage.iter().map(|d| d.base).collect();
        assert_eq!(bases, [32, 9, 5, 8]);
        assert_eq!(mode_shift(&g, m), Some(30));
        let f = TheGuardian::f(&g, m);
        assert_eq!((f.dmg_threshold, f.dmg_taken, f.is_open), (30, 0, true));
    }

    /// :262-280: HP losses count into `dmgTaken` and come off Mode Shift; at the threshold the
    /// count resets, a VFXAction and "Defensive Mode" go to the bottom and the switch is
    /// triggered, after which nothing more counts.
    #[test]
    fn damage_counts_to_the_threshold() {
        let (mut g, m) = guardian();
        let n = g.am.actions.len();
        let mut hit = DamageInfo::normal(Some(Creature::Player), 12);
        crate::monsters::damage(&mut g, m, &mut hit);
        assert_eq!(TheGuardian::f(&g, m).dmg_taken, 12);
        assert_eq!(mode_shift(&g, m), Some(18));
        assert_eq!(g.am.actions.len(), n);
        let mut hit = DamageInfo::normal(Some(Creature::Player), 20);
        crate::monsters::damage(&mut g, m, &mut hit);
        let f = TheGuardian::f(&g, m);
        assert_eq!((f.dmg_taken, f.close_up_triggered), (0, true));
        assert_eq!(mode_shift(&g, m), Some(-2), "written directly, past 0");
        assert_eq!(g.am.actions.len(), n + 2);
        assert!(g.am.actions[n].is_cosmetic());
        match &g.am.actions[n + 1] {
            Action::ChangeState(a) => assert_eq!(a.state_name, "Defensive Mode"),
            other => panic!("{other:?}"),
        }
        crate::monsters::damage(&mut g, m, &mut hit);
        assert_eq!(TheGuardian::f(&g, m).dmg_taken, 0);
        assert_eq!(mode_shift(&g, m), Some(-2));
        assert_eq!(g.am.actions.len(), n + 2);
    }

    /// :215-221, the closed branch (unreachable in a game: `getMove` runs only from `init()`,
    /// while `isOpen` is true): ROLL_ATTACK with `damage[1].base`, an ATTACK.
    #[test]
    fn closed_get_move_sets_roll_attack() {
        let (mut g, m) = guardian();
        TheGuardian::f_mut(&mut g, m).is_open = false;
        TheGuardian::get_move(&mut g, m, 0);
        let mv = g.mons.get(m).move_.unwrap();
        assert_eq!(
            (mv.next_move, mv.intent, mv.base_damage, mv.is_multi_damage),
            (ROLL_ATTACK, Intent::Attack, 9, false)
        );
        assert_eq!(g.mons.get(m).move_history.last(), Some(&ROLL_ATTACK));
        #[cfg(feature = "coverage")]
        assert_eq!(
            g.coverage.count(crate::coverage::Key::Leaf(
                ID,
                LEAF_CLOSED_ROLL_ATTACK as u8
            )),
            1
        );
    }

    /// :226-240, :241-255, :256-257: the queues each state leaves and the fields it sets.
    #[test]
    fn the_three_states() {
        let (mut g, m) = guardian();
        let me = Creature::Monster(m);
        let n = g.am.actions.len();
        TheGuardian::change_state(&mut g, m, "Defensive Mode");
        let classes: Vec<&str> = g.am.actions.iter().skip(n).map(|a| a.class()).collect();
        assert_eq!(
            classes,
            [
                "actions.common.RemoveSpecificPowerAction",
                "actions.common.GainBlockAction",
            ]
        );
        let mo = g.mons.get(m);
        assert_eq!((mo.next_move, mo.intent), (CLOSE_UP, Intent::Buff));
        let f = TheGuardian::f(&g, m);
        assert_eq!((f.dmg_threshold, f.is_open), (40, false));

        g.am.actions.truncate(n);
        TheGuardian::f_mut(&mut g, m).close_up_triggered = true;
        g.core_mut(me).block = 0;
        TheGuardian::change_state(&mut g, m, "Offensive Mode");
        let classes: Vec<&str> = g.am.actions.iter().skip(n).map(|a| a.class()).collect();
        assert_eq!(
            classes,
            [
                "actions.common.ApplyPowerAction",
                "actions.common.ChangeStateAction"
            ],
            "no block, no LoseBlockAction"
        );
        match &g.am.actions[n] {
            Action::ApplyPower(a) => {
                let p = &g.powers[a.power_to_apply];
                assert_eq!(
                    (p.id, p.amount, a.base.amount),
                    (PowerId::ModeShift, 40, 40)
                );
            }
            other => panic!("{other:?}"),
        }
        let f = TheGuardian::f(&g, m);
        assert_eq!((f.is_open, f.close_up_triggered), (true, false));

        g.am.actions.truncate(n);
        g.core_mut(me).block = 17;
        TheGuardian::change_state(&mut g, m, "Offensive Mode");
        match g.am.actions.back() {
            Some(Action::LoseBlock(a)) => {
                assert_eq!((a.base.target, a.base.amount), (Some(me), 17));
            }
            other => panic!("{other:?}"),
        }

        TheGuardian::f_mut(&mut g, m).dmg_taken = 9;
        TheGuardian::change_state(&mut g, m, "Reset Threshold");
        assert_eq!(TheGuardian::f(&g, m).dmg_taken, 0);
    }
}
