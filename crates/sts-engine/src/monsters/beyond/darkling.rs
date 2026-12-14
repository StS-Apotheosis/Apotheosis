//! Java: com/megacrit/cardcrawl/monsters/beyond/Darkling.java (M5, "3 Darklings").
//!
//! The A2 damage, the A7 HP and the A17 Harden (Strength 2, DEFEND_BUFF) are ported literally
//! and verified by lockstep at A0 and A20 (the spec's `ascension`).
//!
//! **Half dead** (DESIGN §4.8, Appendix A): `usePreBattleAction` sets the room's `cannotLose`, so
//! a Darkling brought to 0 HP does not die (`die()` returns while `cannotLose` holds): its
//! `damage` override marks it `halfDead`, runs its powers' `onDeath` and the relics'
//! `onMonsterDeath`, clears its powers and sets COUNT (UNKNOWN), unless every Darkling is half
//! dead, in which case it clears `cannotLose` and its own `halfDead` and calls `die()` on every
//! monster of the group: they die together and none revives. A half-dead Darkling still takes its
//! turn (J:actions/GameActionManager.java:338): COUNT, then REINCARNATE (half its max HP back,
//! REVIVE clears `halfDead`, a new Regrow, the relics' `onSpawnMonster`). It keeps 0 HP while half
//! dead, so cards cannot target it and potions can (DESIGN V6, `input.rs`).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::heal_action::HealAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{self, regrow_power, strength_power};
use crate::relics;
use crate::{cov_leaf, rng, site};

/// `Darkling`.
pub struct Darkling;

/// The generated id the class registers under (`MonsterId::Darkling`).
pub const ID: MonsterId = MonsterId::Darkling;

crate::java_fields! {
    /// J:monsters/beyond/Darkling.java:47-56
    pub struct Fields {
        chomp_dmg: i32 = "chompDmg",
        nip_dmg: i32 = "nipDmg",
        first_move: bool = "firstMove",
    }
}

/// `CHOMP` (:51).
pub const CHOMP: i8 = 1;
/// `HARDEN` (:52).
pub const HARDEN: i8 = 2;
/// `NIP` (:53).
pub const NIP: i8 = 3;
/// `COUNT` (:54).
pub const COUNT: i8 = 4;
/// `REINCARNATE` (:55).
pub const REINCARNATE: i8 = 5;

/// `BLOCK_AMT` (:49).
const BLOCK_AMT: i32 = 12;
/// `CHOMP_AMT` (:50): the hits of a CHOMP (the literal 2 in `getMove` and `takeTurn`).
const CHOMP_AMT: i32 = 2;

const LEAF_REINCARNATE: usize = 0;
const LEAF_FIRST_HARDEN: usize = 1;
const LEAF_FIRST_NIP: usize = 2;
const LEAF_CHOMP: usize = 3;
const LEAF_CHOMP_REROLL: usize = 4;
const LEAF_HARDEN: usize = 5;
const LEAF_NIP_AFTER_HARDEN: usize = 6;
const LEAF_NIP: usize = 7;
const LEAF_NIP_REROLL: usize = 8;

/// `nipDmg`'s roll (:71-76): `monsterHpRng.random(7, 11)`, from A2 `random(9, 13)`.
const NIP_ROLL: (i32, i32) = (7, 11);
const NIP_ROLL_A2: (i32, i32) = (9, 13);

/// `new Darkling(x, y)` (:58-81); the monster joins the current group. `firstMove`'s initialiser
/// (true) runs after `super(…)`. Two `monsterHpRng` draws: `setHp`, then `nipDmg`'s
/// `random(7, 11)` (`random(9, 13)` from A2).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Darkling(Fields {
        chomp_dmg: 0,
        nip_dmg: 0,
        first_move: true,
    });
    g.mons.push_new(r, ID, 56, x, ai);
    // loadAnimation, MathUtils.random() animation time and time scale: cosmetic
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 50, 59);
    } else {
        abstract_monster::set_hp(g, r, 48, 56);
    }
    let (chomp_dmg, nip_dmg) = if g.ascension_level >= 2 {
        let nip = rng!(
            g,
            MonsterHpRng.random_range(NIP_ROLL_A2.0, NIP_ROLL_A2.1),
            site!("Darkling#<init>")
        );
        (9, nip)
    } else {
        let nip = rng!(
            g,
            MonsterHpRng.random_range(NIP_ROLL.0, NIP_ROLL.1),
            site!("Darkling#<init>")
        );
        (8, nip)
    };
    let f = Darkling::f_mut(g, r);
    f.chomp_dmg = chomp_dmg;
    f.nip_dmg = nip_dmg;
    // dialogX: display
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), chomp_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), nip_dmg));
    r
}

/// The HARDEN `setMove` (:139-143, 158-162): DEFEND_BUFF from A17, else DEFEND.
fn set_harden(g: &mut Game, m: MonRef) {
    let intent = if g.ascension_level >= 17 {
        Intent::DefendBuff
    } else {
        Intent::Defend
    };
    abstract_monster::set_move_named(g, m, HARDEN, intent);
}

/// The NIP `setMove(3, ATTACK, damage.get(1).base)`.
fn set_nip(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[1].base;
    abstract_monster::set_move_dmg(g, m, NIP, Intent::Attack, base);
}

impl MonsterClass for Darkling {
    /// Everything the class creates (RegrowPower, StrengthPower, ApplyPowerAction,
    /// ChangeStateAction, DamageAction, GainBlockAction, HealAction, SetMoveAction, SFXAction,
    /// RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// Not Java: NIP's base damage is `nipDmg`, rolled in the constructor (:71-76) and shown
    /// only by NIP's intent or hit (CHOMP's is the ascension's).
    fn rolled_damage(g: &Game) -> Option<crate::monsters::RolledDamage> {
        let (lo, hi) = if g.ascension_level >= 2 {
            NIP_ROLL_A2
        } else {
            NIP_ROLL
        };
        Some(crate::monsters::RolledDamage {
            mv: NIP,
            lo,
            hi,
            slot: 1,
        })
    }

    fn rolled_field(f: &mut Fields) -> Option<&mut i32> {
        Some(&mut f.nip_dmg)
    }

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("CHOMP", CHOMP),
        ("HARDEN", HARDEN),
        ("NIP", NIP),
        ("COUNT", COUNT),
        ("REINCARNATE", REINCARNATE),
    ];

    /// The A0 `getMove` leaves, in source order (:134-172; the A17 HARDENs at :139-140 and
    /// :158-159 are not A0 leaves). The two rerolls recurse into `getMove` with a fresh `aiRng`
    /// draw.
    const AI_LEAVES: &'static [&'static str] = &[
        "reincarnate",
        "first_harden",
        "first_nip",
        "chomp",
        "chomp_reroll",
        "harden",
        "nip_after_harden",
        "nip",
        "nip_reroll",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` draws nothing but its rerolls
    /// (the helpers) and reads `halfDead`, `firstMove` (cleared by the first roll),
    /// `lastMove`/`lastTwoMoves` and its list position (the screen's order). `takeTurn` changes
    /// no field it reads and always queues the roll, but REINCARNATE's "REVIVE" clears
    /// `halfDead` before that roll: [`Darkling::script_after`]. The one trigger is public: the
    /// hit that brings it to 0 HP (`damage`) sets COUNT with its intent at once and again by a
    /// `SetMoveAction` (two history entries, which no `lastMove`/`lastTwoMoves` of the script
    /// can match). **A half-dead Darkling is live for the distributions** (the game still
    /// draws its intent): COUNT, then the roll's REINCARNATE (`halfDead`), then the script
    /// again. A Darkling brought to 0 HP in its own turn (thorns) rolls REINCARNATE behind its
    /// attack and is set back to COUNT by the queued `SetMoveAction`: a roll and a trigger, in
    /// the game's order. Hidden input: `nipDmg` is rolled at construction (`monsterHpRng`), and
    /// a NIP outcome carries it as `base_damage`; the odds do not read it.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): REINCARNATE queues `ChangeStateAction(this, "REVIVE")`
    /// (:122; `halfDead` cleared, :181-182) ahead of its `RollMoveAction`, so the roll behind it
    /// runs the script of a live Darkling: the probe's hint says so to `getMove`. Every move is
    /// followed by the roll (after COUNT: REINCARNATE, the Darkling still half dead).
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == REINCARNATE {
            crate::move_dist::set_hint(g, 1);
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:84-87): the room's `cannotLose` set at once (not an action), then
    /// Regrow for itself (the three-argument ApplyPowerAction: the stack amount is the power's
    /// amount, -1).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        g.room.cannot_lose = true;
        let me = Creature::Monster(m);
        let p = regrow_power::new(me);
        let amount = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:90-131). CHOMP: `ChangeStateAction(this, "ATTACK")`, `WaitAction(0.5F)`, two
    /// DamageActions with `damage.get(0)`. HARDEN: block 12, and at A17 Strength 2. NIP: the
    /// fast-attack animation and a DamageAction with `damage.get(1)`. COUNT: a
    /// TextAboveCreatureAction (display, a queue slot). REINCARNATE: one SFXAction (an unseeded
    /// `MathUtils.randomBoolean()` and `random(-0.1F, 0.1F)` pick its key and pitch), HealAction
    /// of `maxHealth / 2` (int division), `ChangeStateAction(this, "REVIVE")`, Regrow 1, then the
    /// relics' `onSpawnMonster(this)` at once. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            CHOMP => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                for _ in 0..CHOMP_AMT {
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 0 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            HARDEN => {
                let a = GainBlockAction::new(Some(me), Some(me), BLOCK_AMT);
                add_to_bottom(g, Action::GainBlock(a));
                if g.ascension_level >= 17 {
                    let p = strength_power::new(me, 2);
                    let a = ApplyPowerAction::new(g, Some(me), Some(me), p, 2);
                    add_to_bottom(g, Action::ApplyPower(a));
                }
            }
            NIP => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            COUNT => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
            }
            REINCARNATE => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                let heal = g.mons.get(m).c.max_hp / 2;
                add_to_bottom(g, Action::Heal(HealAction::new(Some(me), Some(me), heal)));
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "REVIVE")));
                let p = regrow_power::new(me);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
                let mut i = 0;
                while i < g.player.relics.len() {
                    let cme_len = g.player.relics.len();
                    relics::on_spawn_monster(g, i, m);
                    i += 1;
                    crate::cme_guard!(cme_len, g.player.relics.len(), i);
                }
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:134-172). Half dead: REINCARNATE (BUFF). The first move: HARDEN below 50,
    /// else NIP; `firstMove` cleared. Later: below 40, CHOMP (ATTACK ×2, multi) unless it chomped
    /// last or its list index is odd, else again with `aiRng.random(40, 99)`; below 70, HARDEN
    /// unless it hardened last, else NIP; else NIP unless its last two moves were NIP, else again
    /// with `aiRng.random(0, 99)`. `lastIndexOf(this)` is its list position (the object is listed
    /// once).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        // Not Java: `&& hint == 0`, a hypothetical REINCARNATE's "REVIVE" before this roll
        // (`crate::move_dist`; 0 in every real call).
        if g.mons.get(m).c.half_dead && crate::move_dist::hint(g) == 0 {
            cov_leaf!(g, ID, LEAF_REINCARNATE);
            abstract_monster::set_move_named(g, m, REINCARNATE, Intent::Buff);
        } else if Self::f(g, m).first_move {
            if num < 50 {
                if g.ascension_level < 17 {
                    cov_leaf!(g, ID, LEAF_FIRST_HARDEN);
                }
                set_harden(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_FIRST_NIP);
                set_nip(g, m);
            }
            Self::f_mut(g, m).first_move = false;
        } else if num < 40 {
            let even = g.mons.position(m).map_or(-1, |i| i as i32) % 2 == 0;
            if !abstract_monster::last_move(g, m, CHOMP) && even {
                cov_leaf!(g, ID, LEAF_CHOMP);
                let base = g.mons.get(m).damage[0].base;
                abstract_monster::set_move(g, m, CHOMP, Intent::Attack, base, CHOMP_AMT, true);
            } else {
                cov_leaf!(g, ID, LEAF_CHOMP_REROLL);
                abstract_monster::get_move_random_range(g, m, 40, 99, site!("Darkling#getMove"));
            }
        } else if num < 70 {
            if !abstract_monster::last_move(g, m, HARDEN) {
                if g.ascension_level < 17 {
                    cov_leaf!(g, ID, LEAF_HARDEN);
                }
                set_harden(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_NIP_AFTER_HARDEN);
                set_nip(g, m);
            }
        } else if !abstract_monster::last_two_moves(g, m, NIP) {
            cov_leaf!(g, ID, LEAF_NIP);
            set_nip(g, m);
        } else {
            cov_leaf!(g, ID, LEAF_NIP_REROLL);
            abstract_monster::get_move_random_range(g, m, 0, 99, site!("Darkling#getMove"));
        }
    }

    /// `changeState(key)` (:175-184): ATTACK sets animations (display); REVIVE clears
    /// `halfDead`.
    fn change_state(g: &mut Game, m: MonRef, state_name: &'static str) {
        if state_name == "REVIVE" {
            g.mons.get_mut(m).c.half_dead = false;
        }
        // "ATTACK": state.setAnimation/addAnimation, display only
    }

    /// `damage(info)` (:187-229): the base body (whose `die()` call returns while `cannotLose`
    /// holds), then, at 0 HP and not yet half dead, the half-dead block (module docs). The
    /// `else if` branch sets the hit animation only.
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
        let me = Creature::Monster(m);
        if g.core(me).hp <= 0 && !g.core(me).half_dead {
            g.core_mut(me).half_dead = true;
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
            g.core_mut(me).powers.clear();
            // logger.info: not modelled
            let all_dead = !g.mons.list.iter().any(|o| o.id == ID && !o.c.half_dead);
            if !all_dead {
                // Not Java (`crate::world`): `nextMove` is read here, which a world may have
                // sampled.
                crate::world::mark_move_read(g, m);
                if g.mons.get(m).next_move != COUNT {
                    abstract_monster::set_move_named(g, m, COUNT, Intent::Unknown);
                    abstract_monster::create_intent(g, m);
                    let a = SetMoveAction::new(m, COUNT, Intent::Unknown);
                    add_to_bottom(g, Action::SetMove(a));
                }
            } else {
                g.room.cannot_lose = false;
                g.core_mut(me).half_dead = false;
                // A for-each over the group: `die()` never changes the list.
                let mut i = 0;
                while let Some(o) = g.mons.ref_at(i) {
                    let cme_len = g.mons.list.len();
                    crate::monsters::die(g, o);
                    i += 1;
                    crate::cme_guard!(cme_len, g.mons.list.len(), i);
                }
            }
        }
        // else if (owner, not THORNS, output > 0): the Hit animation, display only
    }

    /// `die()` (:232-236): `super.die()` only once the room's `cannotLose` is cleared.
    fn die(g: &mut Game, m: MonRef) {
        if !g.room.cannot_lose {
            abstract_monster::die(g, m, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::settle::{self, Decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn darklings(asc: i32) -> Game {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Darklings3);
        spec.ascension = asc;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(settle::run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    /// Java-cited (J:monsters/beyond/Darkling.java:58-87; MonsterHelper.java:453-454): three
    /// Darklings, two `monsterHpRng` draws each (setHp, then the nip damage), the A2/A7 values;
    /// `cannotLose` and a Regrow each by the first decision.
    #[test]
    fn encounter_and_constructor() {
        for (asc, hp, chomp, nip) in [
            (0, 48..=56, 8, 7..=11),
            (2, 48..=56, 9, 9..=13),
            (7, 50..=59, 9, 9..=13),
        ] {
            let g = darklings(asc);
            assert_eq!(g.mons.list.len(), 3);
            assert!(g.room.cannot_lose);
            for mo in &g.mons.list {
                assert_eq!(mo.id, ID);
                assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
                let f = Darkling::f(&g, mo.r);
                assert_eq!(f.chomp_dmg, chomp);
                assert!(nip.contains(&f.nip_dmg), "A{asc}: {}", f.nip_dmg);
                assert_eq!((mo.damage[0].base, mo.damage[1].base), (chomp, f.nip_dmg));
                assert!(!f.first_move, "the first rollMove cleared it");
                let p = crate::creature::get_power(&g, Creature::Monster(mo.r), PowerId::LifeLink);
                assert_eq!(p.map(|p| g.powers[p].amount), Some(-1));
            }
        }
    }

    /// :187-224: a Darkling brought to 0 HP while another lives goes half dead (no death), loses
    /// its powers and shows COUNT (with a SetMoveAction queued); the last one to go half dead
    /// clears `cannotLose` and kills the whole group, itself no longer half dead, the others
    /// still flagged.
    #[test]
    fn half_dead_then_all_die_together() {
        let mut g = darklings(0);
        let refs: Vec<MonRef> = g.mons.list.iter().map(|m| m.r).collect();
        let kill = |g: &mut Game, m: MonRef| {
            let hp = g.mons.get(m).c.hp;
            let mut info = DamageInfo::new(None, hp, crate::generated::enums::DamageType::HpLoss);
            crate::monsters::damage(g, m, &mut info);
        };
        kill(&mut g, refs[0]);
        let a = g.mons.get(refs[0]);
        assert!(a.c.half_dead && !a.c.is_dying && a.c.hp == 0);
        assert!(a.c.powers.is_empty());
        assert_eq!((a.next_move, a.intent), (COUNT, Intent::Unknown));
        assert!(g.room.cannot_lose);
        kill(&mut g, refs[1]);
        assert!(g.mons.get(refs[1]).c.half_dead);
        kill(&mut g, refs[2]);
        assert!(!g.room.cannot_lose);
        for &r in &refs {
            assert!(g.mons.get(r).c.is_dying, "{r:?}");
        }
        assert!(!g.mons.get(refs[2]).c.half_dead);
        assert!(g.mons.get(refs[0]).c.half_dead && g.mons.get(refs[1]).c.half_dead);
    }

    /// :135-136, :114-127, :181-182: a half-dead Darkling's next move is REINCARNATE; its turn
    /// heals half its max HP, REVIVE clears `halfDead`, and it has Regrow again.
    #[test]
    fn reincarnate_revives() {
        let mut g = darklings(0);
        let r = g.mons.list[0].r;
        let hp = g.mons.get(r).c.hp;
        let mut info = DamageInfo::new(None, hp, crate::generated::enums::DamageType::HpLoss);
        crate::monsters::damage(&mut g, r, &mut info);
        abstract_monster::roll_move(&mut g, r);
        assert_eq!(g.mons.get(r).move_.unwrap().next_move, REINCARNATE);
        abstract_monster::create_intent(&mut g, r);
        g.am.actions.clear();
        Darkling::take_turn(&mut g, r);
        // The queued actions, each run to completion (HealAction, ApplyPowerAction and
        // RollMoveAction queue nothing further).
        while let Some(mut a) = g.am.actions.pop_front() {
            while !a.is_done() {
                a.update(&mut g);
            }
        }
        let mo = g.mons.get(r);
        assert!(!mo.c.half_dead);
        assert_eq!(mo.c.hp, mo.c.max_hp / 2);
        assert!(crate::creature::has_power(
            &g,
            Creature::Monster(r),
            PowerId::LifeLink
        ));
    }
}
