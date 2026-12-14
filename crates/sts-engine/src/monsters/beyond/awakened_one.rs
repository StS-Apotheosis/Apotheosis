//! Java: com/megacrit/cardcrawl/monsters/beyond/AwakenedOne.java (M5, track MBE).
//!
//! The A4 Strength, the A9 HP and the A19 Regenerate and Curiosity amounts are ported
//! literally; A0 and A20 are verified by lockstep (the spec's `ascension`). Phase 1 (`form1`,
//! public: its sprite and moves) cannot be lost: the room's `cannotLose` is set before battle,
//! so the first death (in its own `damage` override, after `super.damage`) makes it half-dead,
//! strips its debuffs, Curiosity and Unawakened, and sets REBIRTH; the rebirth (its next turn's
//! "REBIRTH" state) heals it to full and lets the room be lost again. The final death escapes
//! the Cultists.

use crate::actions::Action;
use crate::actions::clear_card_queue_action::ClearCardQueueAction;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::escape_action::EscapeAction;
use crate::actions::common::heal_action::HealAction;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::actions::unique::can_lose_action::CanLoseAction;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent, PowerType};
use crate::generated::ids::{CardId, MonsterId, PowerId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{curiosity_power, regenerate_monster_power, strength_power, unawakened_power};
use crate::{powers, relics};

/// `AwakenedOne`.
pub struct AwakenedOne;

/// The generated id the class registers under (`MonsterId::AwakenedOne`).
pub const ID: MonsterId = MonsterId::AwakenedOne;

crate::java_fields! {
    /// J:monsters/beyond/AwakenedOne.java:59-89. `saidPower` is written only inside an
    /// `if (saidPower)` (:378-382), so it stays false; `animateParticles` paces the wing
    /// particles (render) but is a declared field the rebirth sets.
    pub struct Fields {
        form1: bool = "form1",
        first_turn: bool = "firstTurn",
        said_power: bool = "saidPower",
        animate_particles: bool = "animateParticles",
    }
}

// Fields the oracle gate's `UNDECLARED_ALLOWED` (xtask/src/oracle_gate.rs) lists,
// with its reason, so not declared:
//   fireTimer: float
//   eye: Bone
//   back: Bone
//   wParticles: ArrayList<AwakenedWingParticle>

/// `SLASH` (:67).
pub const SLASH: i8 = 1;
/// `SOUL_STRIKE` (:68).
pub const SOUL_STRIKE: i8 = 2;
/// `REBIRTH` (:69).
pub const REBIRTH: i8 = 3;
/// `DARK_ECHO` (:76).
pub const DARK_ECHO: i8 = 5;
/// `SLUDGE` (:77).
pub const SLUDGE: i8 = 6;
/// `TACKLE` (:78).
pub const TACKLE: i8 = 8;

const LEAF_FORM1_FIRST_SLASH: usize = 0;
const LEAF_FORM1_LT25_SOUL_STRIKE: usize = 1;
const LEAF_FORM1_LT25_SLASH_AFTER_SOUL_STRIKE: usize = 2;
const LEAF_FORM1_GE25_SLASH: usize = 3;
const LEAF_FORM1_GE25_SOUL_STRIKE_AFTER_SLASHES: usize = 4;
const LEAF_FORM2_FIRST_DARK_ECHO: usize = 5;
const LEAF_FORM2_LT50_SLUDGE: usize = 6;
const LEAF_FORM2_LT50_TACKLE_AFTER_SLUDGES: usize = 7;
const LEAF_FORM2_GE50_TACKLE: usize = 8;
const LEAF_FORM2_GE50_SLUDGE_AFTER_TACKLES: usize = 9;

/// `STAGE_1_HP`, `A_9_STAGE_1_HP` (:62-65): the phase HP, both phases alike.
fn stage_hp(g: &Game) -> i32 {
    if g.ascension_level >= 9 { 320 } else { 300 }
}

/// `new AwakenedOne(x, y)` (:92-123); the monster joins the current group. `super(…, 300, …,
/// x, y)`, then one `monsterHpRng` draw (`setHp(320)` from A9, else `setHp(300)`: `setHp(hp,
/// hp)`, a draw either way); BOSS; the DamageInfos 20, 6, 40, 18, 10. `y` is display.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:59-61, :89) run after `super(...)`, before the body.
    let ai = MonsterAi::AwakenedOne(Fields {
        form1: true,
        first_turn: true,
        said_power: false,
        animate_particles: false,
    });
    g.mons.push_new(r, ID, 300, x, ai);
    let hp = stage_hp(g);
    abstract_monster::set_hp(g, r, hp, hp);
    // loadAnimation, the idle track's MathUtils.random() time, the mixes, the bones and the
    // bone-name log: cosmetic
    g.mons.get_mut(r).ty = EnemyType::Boss;
    // dialogX/Y: text position
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    for dmg in [20, 6, 40, 18, 10] {
        mo.damage.push(DamageInfo::normal(Some(me), dmg));
    }
    r
}

/// `setMove(1, ATTACK, 20)`.
fn set_slash(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_dmg(g, m, SLASH, Intent::Attack, 20);
}

/// `setMove(SS_NAME, 2, ATTACK, 6, 4, true)`.
fn set_soul_strike(g: &mut Game, m: MonRef) {
    abstract_monster::set_move(g, m, SOUL_STRIKE, Intent::Attack, 6, 4, true);
}

/// `setMove(SLUDGE_NAME, 6, ATTACK_DEBUFF, 18)`.
fn set_sludge(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_dmg(g, m, SLUDGE, Intent::AttackDebuff, 18);
}

/// `setMove(8, ATTACK, 10, 3, true)`.
fn set_tackle(g: &mut Game, m: MonRef) {
    abstract_monster::set_move(g, m, TACKLE, Intent::Attack, 10, 3, true);
}

impl MonsterClass for AwakenedOne {
    /// Everything the class creates (RegenerateMonsterPower, CuriosityPower, UnawakenedPower,
    /// StrengthPower, Void through MakeTempCardInDrawPileAction, ApplyPowerAction,
    /// ChangeStateAction, DamageAction, HealAction, CanLoseAction, ClearCardQueueAction,
    /// SetMoveAction, EscapeAction, RollMoveAction, SFXAction and the Shout, Wait, VFX and
    /// attack-animation placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("SLASH", SLASH),
        ("SOUL_STRIKE", SOUL_STRIKE),
        ("REBIRTH", REBIRTH),
        ("DARK_ECHO", DARK_ECHO),
        ("SLUDGE", SLUDGE),
        ("TACKLE", TACKLE),
    ];

    /// The A0 `getMove` leaves, in source order (:245-282): phase 1's first turn (Slash), then
    /// below 25 Soul Strike unless it was the last move, else Slash unless the last two were
    /// Slashes; phase 2's first turn (Dark Echo), then below 50 Sludge unless the last two were
    /// Sludges, else Tackle unless the last two were Tackles.
    const AI_LEAVES: &'static [&'static str] = &[
        "form1_first_slash",
        "form1_lt25_soul_strike",
        "form1_lt25_slash_after_soul_strike",
        "form1_ge25_slash",
        "form1_ge25_soul_strike_after_slashes",
        "form2_first_dark_echo",
        "form2_lt50_sludge",
        "form2_lt50_tackle_after_sludges",
        "form2_ge50_tackle",
        "form2_ge50_sludge_after_tackles",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` draws nothing and reads
    /// `form1`, `firstTurn` and `lastMove`/`lastTwoMoves`; form 1's first roll clears
    /// `firstTurn`. `takeTurn` always queues the roll, and its DARK_ECHO clears `firstTurn`:
    /// [`AwakenedOne::script_after`]. The one trigger is public: the hit that ends form 1
    /// (`damage`) sets REBIRTH with its intent at once and again by a `SetMoveAction` (two
    /// history entries; DARK_ECHO follows without a history read, and form 2's `lastTwoMoves`
    /// never match REBIRTH), with `form1` cleared and `firstTurn` set there. **The half-dead
    /// Awakened One is live for the distributions** (the game still draws its intent): REBIRTH,
    /// then the roll's DARK_ECHO, then form 2's script. Brought to 0 HP in its own turn
    /// (thorns), it rolls DARK_ECHO behind its attack and is set back to REBIRTH by the queued
    /// `SetMoveAction`: a roll and a trigger, in the game's order. The final death sets REBIRTH
    /// once more, on a dying monster (no move to know).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): DARK_ECHO clears `firstTurn` (:173); every move is
    /// followed by the roll (after REBIRTH: DARK_ECHO, `form1` and `firstTurn` as `damage` left
    /// them; the roll does not read `halfDead`).
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == DARK_ECHO {
            Self::f_mut(g, m).first_turn = false;
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:126-145): the music and ambiance are display; the room cannot be
    /// lost; `ApplyPowerAction(this, this, new RegenerateMonsterPower(this, 15))` and
    /// `CuriosityPower(this, 2)` from A19 (10 and 1 below; the three-argument form: stack
    /// amount = the power's amount), `UnawakenedPower(this)` (stack -1), and from A4
    /// `StrengthPower(this, 2)` with stack 2; the boss-seen mark is profile.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        g.room.cannot_lose = true;
        let (regen, curiosity) = if g.ascension_level >= 19 {
            (15, 2)
        } else {
            (10, 1)
        };
        let p = regenerate_monster_power::new(m, regen);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
        let p = curiosity_power::new(me, curiosity);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
        let p = unawakened_power::new(me);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
        if g.ascension_level >= 4 {
            let p = strength_power::new(me, 2);
            let a = ApplyPowerAction::new(g, Some(me), Some(me), p, 2);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    /// `takeTurn()` (:148-207). SLASH: the sound, the "ATTACK_1" state, a Wait, `damage.get(0)`.
    /// SOUL_STRIKE: four times `damage.get(1)`. REBIRTH: the sound, the zoom (VFX) and the
    /// "REBIRTH" state (the switch falls through to `break`). DARK_ECHO: the "ATTACK_2" state, a
    /// Wait, `firstTurn` cleared, the sound, two shock waves (VFX) and `damage.get(2)`. SLUDGE:
    /// the "ATTACK_2" state, a Wait, `damage.get(3)`, and one Void shuffled into the draw pile
    /// (`MakeTempCardInDrawPileAction(new VoidCard(), 1, true, true)`). TACKLE: the sound, then
    /// three times the fast attack animation, a Wait and `damage.get(4)` (its `superFast` flag
    /// is display). Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            SLASH => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(
                    g,
                    Action::ChangeState(ChangeStateAction::new(m, "ATTACK_1")),
                );
                // WaitAction(0.3F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            SOUL_STRIKE => {
                for _ in 0..4 {
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 1 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            REBIRTH => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                // VFXAction(this, new IntenseZoomEffect(...), 0.05F, true)
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "REBIRTH")));
            }
            DARK_ECHO => {
                add_to_bottom(
                    g,
                    Action::ChangeState(ChangeStateAction::new(m, "ATTACK_2")),
                );
                // WaitAction(0.1F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                Self::f_mut(g, m).first_turn = false;
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 2 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            SLUDGE => {
                add_to_bottom(
                    g,
                    Action::ChangeState(ChangeStateAction::new(m, "ATTACK_2")),
                );
                // WaitAction(0.3F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 3 },
                );
                add_to_bottom(g, Action::Damage(a));
                let tmpl = abstract_card::make_copy(CardId::Void, &mut g.ids);
                let c = g.cards.push(tmpl);
                let a = MakeTempCardInDrawPileAction::new4(c, 1, true, true);
                add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
            }
            TACKLE => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                for _ in 0..3 {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
                    // WaitAction(0.06F): FAST_MODE clamps it
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 4 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(key)` (:210-242). "REBIRTH": `maxHealth` back to the phase HP (the Endless
    /// blight and the MonsterHunter mod are out of scope), the "Idle_2" animation, `halfDead`
    /// cleared, the wing particles on, then `HealAction(this, this, maxHealth)` and
    /// `CanLoseAction` at the bottom. "ATTACK_1" and "ATTACK_2" play animations only.
    fn change_state(g: &mut Game, m: MonRef, state_name: &'static str) {
        if state_name == "REBIRTH" {
            let hp = stage_hp(g);
            let me = Creature::Monster(m);
            g.mons.get_mut(m).c.max_hp = hp;
            g.mons.get_mut(m).c.half_dead = false;
            Self::f_mut(g, m).animate_particles = true;
            let max_hp = g.mons.get(m).c.max_hp;
            let a = HealAction::new(Some(me), Some(me), max_hp);
            add_to_bottom(g, Action::Heal(a));
            add_to_bottom(g, Action::CanLose(CanLoseAction::new()));
        }
    }

    /// `getMove(num)` (:245-282). Phase 1: the first turn is Slash (and clears `firstTurn`);
    /// phase 2's first turn is Dark Echo (`firstTurn` is cleared by `takeTurn`).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if Self::f(g, m).form1 {
            if Self::f(g, m).first_turn {
                cov_leaf!(g, ID, LEAF_FORM1_FIRST_SLASH);
                set_slash(g, m);
                Self::f_mut(g, m).first_turn = false;
                return;
            }
            if num < 25 {
                if !abstract_monster::last_move(g, m, SOUL_STRIKE) {
                    cov_leaf!(g, ID, LEAF_FORM1_LT25_SOUL_STRIKE);
                    set_soul_strike(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_FORM1_LT25_SLASH_AFTER_SOUL_STRIKE);
                    set_slash(g, m);
                }
            } else if !abstract_monster::last_two_moves(g, m, SLASH) {
                cov_leaf!(g, ID, LEAF_FORM1_GE25_SLASH);
                set_slash(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_FORM1_GE25_SOUL_STRIKE_AFTER_SLASHES);
                set_soul_strike(g, m);
            }
        } else {
            if Self::f(g, m).first_turn {
                cov_leaf!(g, ID, LEAF_FORM2_FIRST_DARK_ECHO);
                abstract_monster::set_move_dmg(g, m, DARK_ECHO, Intent::Attack, 40);
                return;
            }
            if num < 50 {
                if !abstract_monster::last_two_moves(g, m, SLUDGE) {
                    cov_leaf!(g, ID, LEAF_FORM2_LT50_SLUDGE);
                    set_sludge(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_FORM2_LT50_TACKLE_AFTER_SLUDGES);
                    set_tackle(g, m);
                }
            } else if !abstract_monster::last_two_moves(g, m, TACKLE) {
                cov_leaf!(g, ID, LEAF_FORM2_GE50_TACKLE);
                set_tackle(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_FORM2_GE50_SLUDGE_AFTER_TACKLES);
                set_sludge(g, m);
            }
        }
    }

    /// `damage(info)` (:285-330): `super.damage(info)` (which calls `die()`: a no-op while the
    /// room cannot be lost), the "Hit" animation (cosmetic), then at `currentHealth <= 0` while
    /// not half-dead: half-dead if the room cannot be lost; every power's `onDeath` and every
    /// relic's `onMonsterDeath` (enhanced-fors whose bodies only queue; at the final death they
    /// run a second time after `die()`'s, as in Java); `ClearCardQueueAction` at the top; the
    /// DEBUFF powers and Curiosity, Unawakened and Shackled dropped from the list (no
    /// `onRemove`); `setMove(3, UNKNOWN)` and `createIntent()`; the shout and a `SetMoveAction(this,
    /// 3, UNKNOWN)` at the bottom; `applyPowers()`; `firstTurn` true and `form1` false (the
    /// achievement is profile).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
        let me = Creature::Monster(m);
        if g.core(me).hp <= 0 && !g.core(me).half_dead {
            if g.room.cannot_lose {
                g.core_mut(me).half_dead = true;
            }
            let mut i = 0;
            while i < g.core(me).powers.len() {
                let cme_len = g.core(me).powers.len();
                let p = g.core(me).powers[i];
                powers::on_death(g, p);
                i += 1;
                crate::cme_guard!(cme_len, g.core(me).powers.len(), i);
            }
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_monster_death(g, i, m);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
            add_to_top(g, Action::ClearCardQueue(ClearCardQueueAction::new()));
            let mut i = 0;
            while i < g.core(me).powers.len() {
                let p = g.core(me).powers[i];
                let pw = &g.powers[p];
                let drop = pw.ty == PowerType::Debuff
                    || matches!(
                        pw.id,
                        PowerId::Curiosity | PowerId::Unawakened | PowerId::Shackled
                    );
                if drop {
                    g.core_mut(me).powers.remove(i);
                } else {
                    i += 1;
                }
            }
            abstract_monster::set_move_named(g, m, REBIRTH, Intent::Unknown);
            abstract_monster::create_intent(g, m);
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Shout));
            let a = SetMoveAction::new(m, REBIRTH, Intent::Unknown);
            add_to_bottom(g, Action::SetMove(a));
            abstract_monster::apply_powers(g, m);
            let f = Self::f_mut(g, m);
            f.first_turn = true;
            f.form1 = false;
        }
    }

    /// `die()` (:373-395): only while the room can be lost: `super.die()`, the shake and rumble
    /// (display), the `saidPower` branch (never taken: it is set only inside its own test), an
    /// `EscapeAction` at the bottom for every listed Cultist not dying (an enhanced-for whose
    /// body only queues), `onBossVictoryLogic()`; the unlocks and `onFinalBossVictoryLogic()` are
    /// profile and display.
    fn die(g: &mut Game, m: MonRef) {
        if !g.room.cannot_lose {
            abstract_monster::die(g, m, true);
            let mut mi = 0;
            while let Some(o) = g.mons.ref_at(mi) {
                let cme_len = g.mons.list.len();
                mi += 1;
                let mo = g.mons.get(o);
                if !mo.c.is_dying && mo.id == MonsterId::Cultist {
                    add_to_bottom(g, Action::Escape(EscapeAction::new(o)));
                }
                crate::cme_guard!(cme_len, g.mons.list.len(), mi);
            }
            abstract_monster::on_boss_victory_logic(g, m);
        }
    }
}

// `update()` (:333-353): `super.update()`, then while not dying and `animateParticles` the
// `fireTimer` paces an eye particle and a wing particle (`Gdx.graphics.getDeltaTime()`), and the
// wing particles are updated and pruned: rendering only, no hook. `render` (:356-370): rendering.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// An Awakened One combat at its first decision (the pre-battle actions have run).
    fn awakened(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(19, EncounterId::AwakenedOne);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[2].r;
        (g, r)
    }

    /// Java-cited (J:monsters/beyond/AwakenedOne.java:92-145; MonsterHelper.java:489-492): two
    /// Cultists then the boss; BOSS; the A9 HP; the five DamageInfos; the room cannot be lost;
    /// Regenerate, Curiosity and Unawakened (A19 amounts) and the A4 Strength after the
    /// pre-battle actions; the first move is Slash.
    #[test]
    fn encounter_constructor_and_pre_battle() {
        for (asc, hp, regen, cur, str_) in [
            (0, 300, 10, 1, 0),
            (4, 300, 10, 1, 2),
            (9, 320, 10, 1, 2),
            (19, 320, 15, 2, 2),
        ] {
            let (g, r) = awakened(asc);
            assert_eq!(g.mons.list.len(), 3);
            assert_eq!(g.mons.list[0].id, MonsterId::Cultist);
            let mo = g.mons.get(r);
            assert_eq!(
                (mo.id, mo.ty, mo.c.max_hp, mo.c.hp),
                (ID, EnemyType::Boss, hp, hp),
                "A{asc}"
            );
            let bases: Vec<i32> = mo.damage.iter().map(|d| d.base).collect();
            assert_eq!(bases, [20, 6, 40, 18, 10]);
            assert_eq!(mo.move_.unwrap().next_move, SLASH);
            assert!(g.room.cannot_lose);
            let me = Creature::Monster(r);
            let amount = |id: PowerId| {
                g.core(me)
                    .powers
                    .iter()
                    .find(|&&p| g.powers[p].id == id)
                    .map(|&p| g.powers[p].amount)
            };
            assert_eq!(amount(PowerId::Regenerate), Some(regen), "A{asc}");
            assert_eq!(amount(PowerId::Curiosity), Some(cur), "A{asc}");
            assert_eq!(amount(PowerId::Unawakened), Some(-1));
            assert_eq!(
                amount(PowerId::Strength),
                (str_ > 0).then_some(str_),
                "A{asc}"
            );
            let f = AwakenedOne::f(&g, r);
            assert!(f.form1 && !f.first_turn && !f.said_power && !f.animate_particles);
        }
    }

    /// :285-330 and :210-233: a lethal hit in phase 1 leaves it half-dead at 0 HP (not dying),
    /// with Regenerate and the A4 Strength kept but Curiosity and Unawakened dropped, REBIRTH
    /// set, the ClearCardQueueAction at the top and the shout and SetMoveAction at the bottom;
    /// draining the queue runs its REBIRTH turn: full HP, half-dead cleared, the room can be
    /// lost, and Dark Echo is next (form 2's first turn).
    #[test]
    fn phase_1_death_is_a_rebirth() {
        let (mut g, m) = awakened(4);
        let me = Creature::Monster(m);
        let n = g.am.actions.len();
        let mut info = DamageInfo::normal(Some(Creature::Player), 500);
        info.output = 500;
        AwakenedOne::damage(&mut g, m, &mut info);
        let c = &g.mons.get(m).c;
        assert!((c.hp, c.half_dead, c.is_dying) == (0, true, false));
        let ids: Vec<PowerId> = g.core(me).powers.iter().map(|&p| g.powers[p].id).collect();
        assert_eq!(ids, [PowerId::Regenerate, PowerId::Strength]);
        assert_eq!(g.mons.get(m).next_move, REBIRTH);
        assert_eq!(g.mons.get(m).intent, Intent::Unknown);
        let classes: Vec<&str> = g.am.actions.iter().map(|a| a.class()).collect();
        assert_eq!(classes[0], "actions.ClearCardQueueAction");
        assert_eq!(
            &classes[classes.len() - 2..],
            [
                "actions.animations.ShoutAction",
                "actions.common.SetMoveAction"
            ]
        );
        assert_eq!(classes.len(), n + 3);
        let f = AwakenedOne::f(&g, m);
        assert!(!f.form1 && f.first_turn);
        // The Cultists are alive, so the fight goes on: the rebirth's actions drain, then the
        // turn ends and the REBIRTH move plays in the monster turn.
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        assert_eq!(g.mons.get(m).next_move, REBIRTH);
        crate::input::apply_input(&mut g, crate::input::Input::End).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let c = &g.mons.get(m).c;
        assert_eq!((c.hp, c.max_hp, c.half_dead), (300, 300, false));
        assert!(!g.room.cannot_lose);
        assert!(AwakenedOne::f(&g, m).animate_particles);
        assert_eq!(g.mons.get(m).next_move, DARK_ECHO);
    }

    /// :373-395: once the room can be lost, a lethal hit is a real death: dying, and an
    /// EscapeAction for each living Cultist at the bottom.
    #[test]
    fn final_death_escapes_the_cultists() {
        let (mut g, m) = awakened(0);
        g.room.cannot_lose = false;
        AwakenedOne::f_mut(&mut g, m).form1 = false;
        g.mons.get_mut(m).c.half_dead = false;
        g.mons.list[0].c.is_dying = true;
        let n = g.am.actions.len();
        let mut info = DamageInfo::normal(Some(Creature::Player), 500);
        info.output = 500;
        AwakenedOne::damage(&mut g, m, &mut info);
        assert!(g.mons.get(m).c.is_dying);
        let classes: Vec<&str> = g.am.actions.iter().map(|a| a.class()).collect();
        assert_eq!(
            classes
                .iter()
                .filter(|c| **c == "actions.common.EscapeAction")
                .count(),
            1
        );
        assert!(classes.len() > n);
    }
}
