//! Java: com/megacrit/cardcrawl/monsters/city/BronzeAutomaton.java (M5, a City boss).
//!
//! The A4 damage and Strength, the A9 HP and Block and the A19 Boost after Hyper Beam are ported
//! literally and verified by lockstep at A0 and A20 (the spec's `ascension`). The AI never reads
//! `num`: Spawn Orbs, then Flail and Boost in turn, Hyper Beam every fifth such move (`numTurns`
//! reaching 4), Stunned after it (Boost from A19). The orbs are minions (SpawnMonsterAction with
//! MinionPower's constructor); the Automaton's death kills them (`die()`'s SuicideActions).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::common::spawn_monster_action::SpawnMonsterAction;
use crate::actions::common::suicide_action::SuicideAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::actions::utility::hide_health_bar_action::HideHealthBarAction;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::MonsterId;
use crate::monsters::city::bronze_orb;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{Power, PowerCtor, artifact_power, minion_power, strength_power};

/// `BronzeAutomaton`.
pub struct BronzeAutomaton;

/// The generated id the class registers under (`MonsterId::BronzeAutomaton`).
pub const ID: MonsterId = MonsterId::BronzeAutomaton;

crate::java_fields! {
    /// J:monsters/city/BronzeAutomaton.java:46-55
    pub struct Fields {
        flail_dmg: i32 = "flailDmg",
        beam_dmg: i32 = "beamDmg",
        str_amt: i32 = "strAmt",
        block_amt: i32 = "blockAmt",
        num_turns: i32 = "numTurns",
        first_turn: bool = "firstTurn",
    }
}

/// `FLAIL` (:36).
pub const FLAIL: i8 = 1;
/// `HYPER_BEAM` (:37).
pub const HYPER_BEAM: i8 = 2;
/// `STUNNED` (:38).
pub const STUNNED: i8 = 3;
/// `SPAWN_ORBS` (:39).
pub const SPAWN_ORBS: i8 = 4;
/// `BOOST` (:40).
pub const BOOST: i8 = 5;

const LEAF_FIRST_TURN_SPAWN_ORBS: usize = 0;
const LEAF_FOURTH_TURN_HYPER_BEAM: usize = 1;
const LEAF_STUNNED_AFTER_BEAM: usize = 2;
const LEAF_BOOST: usize = 3;
const LEAF_FLAIL: usize = 4;

/// `new BronzeAutomaton()` (:57-85); the monster joins the current group. `super(…, 300, …,
/// offsetX -50.0F, offsetY 20.0F)`; one `monsterHpRng` draw (`setHp(hp)` = `setHp(hp, hp)`).
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers `numTurns = 0`, `firstTurn = true` run after `super(...)`; the
    // other four have none.
    let ai = MonsterAi::BronzeAutomaton(Fields {
        flail_dmg: 0,
        beam_dmg: 0,
        str_amt: 0,
        block_amt: 0,
        num_turns: 0,
        first_turn: true,
    });
    g.mons.push_new(r, ID, 300, -50.0, ai);
    // loadAnimation, the idle track's MathUtils.random() time: cosmetic
    g.mons.get_mut(r).ty = EnemyType::Boss;
    // dialogX/Y: text position
    let block_amt = if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 320, 320);
        12
    } else {
        abstract_monster::set_hp(g, r, 300, 300);
        9
    };
    let (flail_dmg, beam_dmg, str_amt) = if g.ascension_level >= 4 {
        (8, 50, 4)
    } else {
        (7, 45, 3)
    };
    let f = BronzeAutomaton::f_mut(g, r);
    f.block_amt = block_amt;
    f.flail_dmg = flail_dmg;
    f.beam_dmg = beam_dmg;
    f.str_amt = str_amt;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), flail_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), beam_dmg));
    r
}

/// `new MinionPower(m)` for SpawnMonsterAction (J:actions/common/SpawnMonsterAction.java:67);
/// MinionPower takes no amount.
fn minion(owner: Creature, _amount: i32) -> Power {
    minion_power::new(owner)
}

/// One orb of SPAWN_ORBS (:114-127): a SFXAction (`MathUtils.randomBoolean()` picks its sound
/// key and `MathUtils.random(-0.1F, 0.1F)` its pitch, both unseeded and display), then
/// `SpawnMonsterAction(new BronzeOrb(x, y, count), true)`: the orb is built now (its two
/// `monsterHpRng` draws) and waits, pending, for the action.
fn spawn_orb(g: &mut Game, x: f32, y: f32, count: i32) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
    let o = bronze_orb::new(g, x, y, count);
    g.mons.detach(o);
    let a = SpawnMonsterAction::new(o, Some(PowerCtor(minion)));
    add_to_bottom(g, Action::SpawnMonster(a));
}

impl MonsterClass for BronzeAutomaton {
    /// Everything the class creates (the Bronze Orbs, MinionPower through SpawnMonsterAction,
    /// ArtifactPower, StrengthPower, DamageAction, GainBlockAction, SFXAction, SuicideAction,
    /// HideHealthBarAction, RollMoveAction, the animation, VFX and text placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("FLAIL", FLAIL),
        ("HYPER_BEAM", HYPER_BEAM),
        ("STUNNED", STUNNED),
        ("SPAWN_ORBS", SPAWN_ORBS),
        ("BOOST", BOOST),
    ];

    /// The A0 `getMove` leaves, in source order (:138-160; A19's Boost after Hyper Beam is not
    /// an A0 leaf).
    const AI_LEAVES: &'static [&'static str] = &[
        "first_turn_spawn_orbs",
        "fourth_turn_hyper_beam",
        "stunned_after_beam",
        "boost",
        "flail",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move and never reads its roll: the script is a fixed sequence over `firstTurn`,
    /// `numTurns` (both written only there, on the path taken) and `lastMove`, so every belief
    /// is certain. `takeTurn` changes no field it reads and always queues the roll: the default
    /// `script_after`. STUNNED is set only below A19 (BOOST follows HYPER_BEAM from A19 on).
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:88-94): `ApplyPowerAction(this, this, new ArtifactPower(this,
    /// 3))` at the bottom (the three-argument form: stack amount 3); the music, the ambiance and
    /// the boss-seen flag are audio and profile.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = artifact_power::new(me, 3);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:97-135). FLAIL: the fast-attack animation, two DamageActions with
    /// `damage.get(0)`. HYPER_BEAM: the laser (VFX), the DamageAction with `damage.get(1)`.
    /// STUNNED: the "Stunned" text. SPAWN_ORBS: the orbs at (-300, 200) with count 0 and at (200,
    /// 130) with count 1, each after its SFXAction ([`spawn_orb`]). BOOST: `blockAmt` Block, then
    /// Strength `strAmt`. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            FLAIL => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
                for _ in 0..2 {
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 0 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            HYPER_BEAM => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            STUNNED => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
            }
            SPAWN_ORBS => {
                spawn_orb(g, -300.0, 200.0, 0);
                spawn_orb(g, 200.0, 130.0, 1);
            }
            BOOST => {
                let (block_amt, str_amt) = {
                    let f = Self::f(g, m);
                    (f.block_amt, f.str_amt)
                };
                let a = GainBlockAction::new(Some(me), Some(me), block_amt);
                add_to_bottom(g, Action::GainBlock(a));
                let p = strength_power::new(me, str_amt);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, str_amt);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:138-160). The first move is SPAWN_ORBS; then HYPER_BEAM once `numTurns`
    /// is 4 (resetting it); after HYPER_BEAM, STUNNED (BOOST from A19); else BOOST unless the last
    /// move was STUNNED, BOOST or SPAWN_ORBS, FLAIL (2 hits) if it was, counting `numTurns` up.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        if Self::f(g, m).first_turn {
            cov_leaf!(g, ID, LEAF_FIRST_TURN_SPAWN_ORBS);
            abstract_monster::set_move_named(g, m, SPAWN_ORBS, Intent::Unknown);
            Self::f_mut(g, m).first_turn = false;
        } else if Self::f(g, m).num_turns == 4 {
            cov_leaf!(g, ID, LEAF_FOURTH_TURN_HYPER_BEAM);
            let base = g.mons.get(m).damage[1].base;
            abstract_monster::set_move(g, m, HYPER_BEAM, Intent::Attack, base, 0, false);
            Self::f_mut(g, m).num_turns = 0;
        } else if abstract_monster::last_move(g, m, HYPER_BEAM) {
            if g.ascension_level >= 19 {
                abstract_monster::set_move_named(g, m, BOOST, Intent::DefendBuff);
            } else {
                cov_leaf!(g, ID, LEAF_STUNNED_AFTER_BEAM);
                abstract_monster::set_move_named(g, m, STUNNED, Intent::Stun);
            }
        } else {
            if !abstract_monster::last_move(g, m, STUNNED)
                && !abstract_monster::last_move(g, m, BOOST)
                && !abstract_monster::last_move(g, m, SPAWN_ORBS)
            {
                cov_leaf!(g, ID, LEAF_BOOST);
                abstract_monster::set_move_named(g, m, BOOST, Intent::DefendBuff);
            } else {
                cov_leaf!(g, ID, LEAF_FLAIL);
                let base = g.mons.get(m).damage[0].base;
                abstract_monster::set_move(g, m, FLAIL, Intent::Attack, base, 2, true);
            }
            Self::f_mut(g, m).num_turns += 1;
        }
    }

    /// `die()` (:163-179): `super.die()`, `onBossVictoryLogic()`, then over the room's list (an
    /// enhanced-for whose body only queues) for every monster neither dead nor dying, at the
    /// top: HideHealthBarAction, SuicideAction (relics triggered), the flame VFX, so each
    /// monster's three run VFX, Suicide, HideHealthBar, the last monster's first. The shake, the
    /// rumble and the unlocks are cosmetic and profile.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        abstract_monster::on_boss_victory_logic(g, m);
        let mut mi = 0;
        while let Some(o) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            let c = &g.mons.get(o).c;
            if !c.is_dead && !c.is_dying {
                let a = HideHealthBarAction::new(Creature::Monster(o));
                add_to_top(g, Action::HideHealthBar(a));
                add_to_top(g, Action::Suicide(SuicideAction::new(o, true)));
                add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    /// SPAWN_ORBS's two Bronze Orbs: it is only ever the first move.
    fn spawns() -> &'static [MonsterId] {
        &[MonsterId::BronzeOrb, MonsterId::BronzeOrb]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/city/BronzeAutomaton.java; MonsterHelper.java:432-433).

    use super::*;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// An Automaton fight at its first decision (the pre-battle actions have run).
    fn automaton(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(11, EncounterId::Automaton);
        spec.act = 2;
        spec.floor = 33;
        spec.room = crate::spec::SpecRoom::Boss;
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// :57-94: BOSS, the A4/A9 values, Artifact 3 after the pre-battle actions, SPAWN_ORBS first.
    #[test]
    fn encounter_and_constructor() {
        for (asc, hp, vals) in [
            (0, 300, (7, 45, 3, 9)),
            (4, 300, (8, 50, 4, 9)),
            (9, 320, (8, 50, 4, 12)),
            (20, 320, (8, 50, 4, 12)),
        ] {
            let (g, r) = automaton(asc);
            assert_eq!(g.mons.list.len(), 1);
            let mo = g.mons.get(r);
            assert_eq!((mo.id, mo.ty, mo.c.max_hp), (ID, EnemyType::Boss, hp));
            let f = BronzeAutomaton::f(&g, r);
            assert_eq!(
                (f.flail_dmg, f.beam_dmg, f.str_amt, f.block_amt),
                vals,
                "A{asc}"
            );
            assert_eq!((f.num_turns, f.first_turn), (0, false));
            let me = Creature::Monster(r);
            assert_eq!(
                crate::creature::get_power(&g, me, PowerId::Artifact).map(|p| g.powers[p].amount),
                Some(3)
            );
            assert_eq!(mo.next_move, SPAWN_ORBS);
        }
    }

    /// :138-160 at A0 and A19: the whole cycle, which never reads `num`.
    #[test]
    fn the_move_cycle() {
        for (asc, after_beam) in [(0, STUNNED), (19, BOOST)] {
            let (mut g, r) = automaton(asc);
            let mut seen = vec![g.mons.get(r).move_.unwrap().next_move];
            for _ in 0..13 {
                BronzeAutomaton::get_move(&mut g, r, 0);
                seen.push(g.mons.get(r).move_.unwrap().next_move);
            }
            // The after-beam branch counts no turn, and both STUNNED and BOOST make the next
            // move FLAIL.
            let want = [
                SPAWN_ORBS, FLAIL, BOOST, FLAIL, BOOST, HYPER_BEAM, after_beam, FLAIL, BOOST,
                FLAIL, BOOST, HYPER_BEAM, after_beam, FLAIL,
            ];
            assert_eq!(seen, want, "A{asc}");
        }
    }
}
