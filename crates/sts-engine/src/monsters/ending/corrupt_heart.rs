//! Java: com/megacrit/cardcrawl/monsters/ending/CorruptHeart.java (A4-M).
//!
//! Act 4's boss. The A4 damage and Blood Shot count, the A9 HP and the A19 Invincible (200) and
//! Beat of Death (2) are ported literally; A0 and A20 are verified by lockstep (the spec's
//! `ascension`). Its first move is Debilitate; then two attacks and a buff, in a cycle of three;
//! the buffs escalate with `buffCount` (Artifact 2, Beat of Death +1, Painful Stabs, Strength 10,
//! then Strength 50 each time), each after Strength 2 that first cancels any negative Strength.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::enums::{DamageType, EnemyType, Intent};
use crate::generated::ids::{CardId, MonsterId, PowerId};
use crate::generated::ui_consts::{HEIGHT, WIDTH};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{
    artifact_power, beat_of_death_power, frail_power, invincible_power, painful_stabs_power,
    strength_power, vulnerable_power, weak_power,
};
use crate::{rng, site};

/// `CorruptHeart`.
pub struct CorruptHeart;

/// The generated id the class registers under (`MonsterId::CorruptHeart`).
pub const ID: MonsterId = MonsterId::CorruptHeart;

crate::java_fields! {
    /// J:monsters/ending/CorruptHeart.java:49-52
    pub struct Fields {
        blood_hit_count: i32 = "bloodHitCount",
        is_first_move: bool = "isFirstMove",
        move_count: i32 = "moveCount",
        buff_count: i32 = "buffCount",
    }
}

// Fields the oracle gate's `UNDECLARED_ALLOWED` (xtask/src/oracle_gate.rs) lists,
// with its reason, so not declared:
//   animListener: HeartAnimListener

/// `BLOOD_SHOTS` (:44).
pub const BLOOD_SHOTS: i8 = 1;
/// `ECHO_ATTACK` (:45).
pub const ECHO_ATTACK: i8 = 2;
/// `DEBILITATE` (:46).
pub const DEBILITATE: i8 = 3;
/// `GAIN_ONE_STRENGTH` (:47).
pub const GAIN_ONE_STRENGTH: i8 = 4;

const LEAF_FIRST_DEBILITATE: usize = 0;
const LEAF_C0_BOOL_BLOOD_SHOTS: usize = 1;
const LEAF_C0_ECHO: usize = 2;
const LEAF_C1_ECHO: usize = 3;
const LEAF_C1_BLOOD_SHOTS_AFTER_ECHO: usize = 4;
const LEAF_C2_BUFF: usize = 5;

/// `new CorruptHeart()` (:54-76); the monster joins the current group. `super(…, 750, …,
/// offsetX -50.0F, offsetY 30.0F)`; the animation, its time scale and the `animListener` are
/// display; BOSS; one `monsterHpRng` draw (`setHp(800)` from A9, else `setHp(750)`: `setHp(hp,
/// hp)`, a draw either way); from A4 the DamageInfos 45 (Echo) and 2 (a Blood Shot) and
/// `bloodHitCount` 15, else 40, 2 and 12.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:43, 50-52) run after `super(...)`: `isFirstMove = true`,
    // `moveCount = 0`, `buffCount = 0` (and the listener); `bloodHitCount` is set below.
    let ai = MonsterAi::CorruptHeart(Fields {
        blood_hit_count: 0,
        is_first_move: true,
        move_count: 0,
        buff_count: 0,
    });
    g.mons.push_new(r, ID, 750, -50.0, ai);
    // loadAnimation, setAnimation, setTimeScale, state.addListener(animListener): display
    g.mons.get_mut(r).ty = EnemyType::Boss;
    if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 800, 800);
    } else {
        abstract_monster::set_hp(g, r, 750, 750);
    }
    let (echo, blood_hits) = if g.ascension_level >= 4 {
        (45, 15)
    } else {
        (40, 12)
    };
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::new(Some(me), echo, DamageType::Normal));
    mo.damage
        .push(DamageInfo::new(Some(me), 2, DamageType::Normal));
    CorruptHeart::f_mut(g, r).blood_hit_count = blood_hits;
    r
}

/// `setMove(1, ATTACK, damage.get(1).base, bloodHitCount, true)`.
fn set_blood_shots(g: &mut Game, m: MonRef) {
    let dmg = g.mons.get(m).damage[1].base;
    let n = CorruptHeart::f(g, m).blood_hit_count;
    abstract_monster::set_move(g, m, BLOOD_SHOTS, Intent::Attack, dmg, n, true);
}

/// `setMove(2, ATTACK, damage.get(0).base)`.
fn set_echo(g: &mut Game, m: MonRef) {
    let dmg = g.mons.get(m).damage[0].base;
    abstract_monster::set_move_dmg(g, m, ECHO_ATTACK, Intent::Attack, dmg);
}

/// `new MakeTempCardInDrawPileAction(card, 1, true, false, false, x, Settings.HEIGHT / 2.0F)`
/// (:133-142): one status card at a random spot of the draw pile, shown at `x`.
fn status_into_draw_pile(g: &mut Game, id: CardId, x: f32) {
    let tmpl = abstract_card::make_copy(id, &mut g.ids);
    let c = g.cards.push(tmpl);
    let mut a = MakeTempCardInDrawPileAction::new(c, 1, true, false, false);
    a.x = x;
    a.y = HEIGHT as f32 / 2.0;
    add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
}

impl MonsterClass for CorruptHeart {
    /// Everything the class creates (InvinciblePower, BeatOfDeathPower, Vulnerable, Weak, Frail,
    /// Strength, Artifact, PainfulStabsPower; Dazed, Slimed, Wound, Burn and Void through
    /// MakeTempCardInDrawPileAction; ApplyPowerAction, DamageAction, RollMoveAction and the VFX
    /// placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("BLOOD_SHOTS", BLOOD_SHOTS),
        ("ECHO_ATTACK", ECHO_ATTACK),
        ("DEBILITATE", DEBILITATE),
        ("GAIN_ONE_STRENGTH", GAIN_ONE_STRENGTH),
    ];

    /// The A0 `getMove` leaves, in source order (:177-203): the first move is Debilitate; then
    /// by `moveCount % 3`: 0 is `aiRng.randomBoolean()`, Blood Shots or Echo; 1 is Echo unless
    /// Echo was the last move, then Blood Shots; 2 is the buff.
    const AI_LEAVES: &'static [&'static str] = &[
        "first_debilitate",
        "c0_bool_blood_shots",
        "c0_echo",
        "c1_echo",
        "c1_blood_shots_after_echo",
        "c2_buff",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (one `randomBoolean()` at `moveCount % 3 == 0`, `lastMove`); it clears `isFirstMove`
    /// on the first roll and raises `moveCount` on every later one (the same on each path).
    /// `takeTurn` always queues the roll and changes only `buffCount`, which the script does
    /// not read (it picks GAIN_ONE_STRENGTH's buff): the default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:79-95): the music and the ambiance are audio and display;
    /// `ApplyPowerAction(this, this, new InvinciblePower(this, n), n)` with n = 300, 200 from A19,
    /// then `ApplyPowerAction(this, this, new BeatOfDeathPower(this, b), b)` with b = 1, 2 from
    /// A19.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let mut invincible_amt = 300;
        if g.ascension_level >= 19 {
            invincible_amt -= 100;
        }
        let mut beat_amount = 1;
        if g.ascension_level >= 19 {
            beat_amount += 1;
        }
        let p = invincible_power::new(me, invincible_amt);
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, invincible_amt);
        add_to_bottom(g, Action::ApplyPower(a));
        let p = beat_of_death_power::new(me, beat_amount);
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, beat_amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:98-174). BLOOD_SHOTS: the BloodShotEffect VFXAction, then `bloodHitCount`
    /// times `damage.get(1)` (`superFast`: read only under !FAST_MODE). ECHO_ATTACK: the
    /// ViceCrushEffect VFXAction and `damage.get(0)`. DEBILITATE: the VFX, Vulnerable, Weak and
    /// Frail 2 on the player (monster-sourced, stack 2), then one each of Dazed, Slimed, Wound,
    /// Burn and Void at random spots of the draw pile (shown at `WIDTH * 0.2F`, `0.35F`,
    /// `0.5F`, `0.65F`, `0.8F`). GAIN_ONE_STRENGTH: `additionalAmount` = -Strength when the
    /// Heart's Strength is negative (read now), else 0; two VFX; Strength `additionalAmount + 2`;
    /// then by `buffCount` Artifact 2, Beat of Death 1, Painful Stabs (the three-argument form:
    /// stack = its amount), Strength 10, or Strength 50; `buffCount++`. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            BLOOD_SHOTS => {
                // VFXAction(BloodShotEffect, 0.25F) under FAST_MODE
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                for _ in 0..Self::f(g, m).blood_hit_count {
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 1 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            ECHO_ATTACK => {
                // VFXAction(ViceCrushEffect, 0.5F)
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            DEBILITATE => {
                // VFXAction(HeartMegaDebuffEffect)
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let p = vulnerable_power::new(g, Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
                let p = weak_power::new(Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
                let p = frail_power::new(Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
                let w = WIDTH as f32;
                status_into_draw_pile(g, CardId::Dazed, w * 0.2);
                status_into_draw_pile(g, CardId::Slimed, w * 0.35);
                status_into_draw_pile(g, CardId::Wound, w * 0.5);
                status_into_draw_pile(g, CardId::Burn, w * 0.65);
                status_into_draw_pile(g, CardId::Void, w * 0.8);
            }
            GAIN_ONE_STRENGTH => {
                let mut additional_amount = 0;
                if let Some(s) = get_power(g, me, PowerId::Strength)
                    && g.powers[s].amount < 0
                {
                    additional_amount = -g.powers[s].amount;
                }
                // VFXAction(BorderFlashEffect), VFXAction(HeartBuffEffect)
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let n = additional_amount + 2;
                let p = strength_power::new(me, n);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, n);
                add_to_bottom(g, Action::ApplyPower(a));
                let a = match Self::f(g, m).buff_count {
                    0 => {
                        let p = artifact_power::new(me, 2);
                        ApplyPowerAction::new(g, Some(me), Some(me), p, 2)
                    }
                    1 => {
                        let p = beat_of_death_power::new(me, 1);
                        ApplyPowerAction::new(g, Some(me), Some(me), p, 1)
                    }
                    2 => {
                        let p = painful_stabs_power::new(me);
                        let stack = p.amount;
                        ApplyPowerAction::new(g, Some(me), Some(me), p, stack)
                    }
                    3 => {
                        let p = strength_power::new(me, 10);
                        ApplyPowerAction::new(g, Some(me), Some(me), p, 10)
                    }
                    _ => {
                        let p = strength_power::new(me, 50);
                        ApplyPowerAction::new(g, Some(me), Some(me), p, 50)
                    }
                };
                add_to_bottom(g, Action::ApplyPower(a));
                Self::f_mut(g, m).buff_count += 1;
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:177-203): Debilitate first (`isFirstMove` cleared; `moveCount` stays),
    /// then by `moveCount % 3` (`AI_LEAVES`) and `moveCount++`.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        if Self::f(g, m).is_first_move {
            cov_leaf!(g, ID, LEAF_FIRST_DEBILITATE);
            abstract_monster::set_move_named(g, m, DEBILITATE, Intent::StrongDebuff);
            Self::f_mut(g, m).is_first_move = false;
            return;
        }
        match Self::f(g, m).move_count % 3 {
            0 => {
                if rng!(g, AiRng.random_boolean(), site!("CorruptHeart#getMove")) {
                    cov_leaf!(g, ID, LEAF_C0_BOOL_BLOOD_SHOTS);
                    set_blood_shots(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_C0_ECHO);
                    set_echo(g, m);
                }
            }
            1 => {
                if !abstract_monster::last_move(g, m, ECHO_ATTACK) {
                    cov_leaf!(g, ID, LEAF_C1_ECHO);
                    set_echo(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_C1_BLOOD_SHOTS_AFTER_ECHO);
                    set_blood_shots(g, m);
                }
            }
            _ => {
                cov_leaf!(g, ID, LEAF_C2_BUFF);
                abstract_monster::set_move_named(g, m, GAIN_ONE_STRENGTH, Intent::Buff);
            }
        }
        Self::f_mut(g, m).move_count += 1;
    }

    /// `die()` (:206-214): only while the room can be lost: `super.die()`, the listener's
    /// removal (display), `onBossVictoryLogic()`; `onFinalBossVictoryLogic()` (the clock and the
    /// achievements, J:monsters/AbstractMonster.java:1262-1297) and `stopClock` are profile and
    /// display.
    fn die(g: &mut Game, m: MonRef) {
        if !g.room.cannot_lose {
            abstract_monster::die(g, m, true);
            abstract_monster::on_boss_victory_logic(g, m);
        }
    }
}
