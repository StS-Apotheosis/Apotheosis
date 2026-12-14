//! Java: com/megacrit/cardcrawl/monsters/exordium/SlimeBoss.java
//!
//! A0 and the A4/A9/A19 branches are verified by lockstep at every level (the spec's `ascension`,
//! since 2026-10-01).
//!
//! STICKY → PREP_SLAM → SLAM → STICKY…, each set in `takeTurn` (`getMove` acts only on the first
//! turn; there is no RollMoveAction). At half HP the `damage` override replaces the next move with
//! SPLIT, which dies by SuicideAction and spawns a Spike Slime (L) at -385 and an Acid Slime (L) at
//! 120, each with the boss's current HP, through the large slimes' split code
//! ([`acid_slime_l::split`]); they split in turn into four M slimes.

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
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
use crate::monsters::exordium::{acid_slime_l, spike_slime_l};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::split_power;

/// `SlimeBoss`.
pub struct SlimeBoss;

/// The generated id the class registers under (`MonsterId::SlimeBoss`).
pub const ID: MonsterId = MonsterId::SlimeBoss;

crate::java_fields! {
    /// J:monsters/exordium/SlimeBoss.java:52-63
    pub struct Fields {
        tackle_dmg: i32 = "tackleDmg",
        slam_dmg: i32 = "slamDmg",
        first_turn: bool = "firstTurn",
    }
}

/// `SLAM` (:55).
pub const SLAM: i8 = 1;
/// `PREP_SLAM` (:56).
pub const PREP_SLAM: i8 = 2;
/// `SPLIT` (:57).
pub const SPLIT: i8 = 3;
/// `STICKY` (:58).
pub const STICKY: i8 = 4;

const LEAF_FIRST_TURN_STICKY: usize = 0;

/// `new SlimeBoss()` (:65-90); the monster joins the current group.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialiser `firstTurn = true` (:63) runs after `super(...)`, before the body;
    // `tackleDmg` and `slamDmg` have none.
    let ai = MonsterAi::SlimeBoss(Fields {
        tackle_dmg: 0,
        slam_dmg: 0,
        first_turn: true,
    });
    // super(NAME, "SlimeBoss", 140, 0.0F, -30.0F, 400.0F, 350.0F, null, 0.0F, 28.0F)
    g.mons.push_new(r, ID, 140, 0.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Boss;
    // dialogX/Y: display
    // setHp(hp) = setHp(hp, hp): one monsterHpRng draw either way.
    if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 150, 150);
    } else {
        abstract_monster::set_hp(g, r, 140, 140);
    }
    let (tackle, slam) = if g.ascension_level >= 4 {
        (10, 38)
    } else {
        (9, 35)
    };
    let f = SlimeBoss::f_mut(g, r);
    f.tackle_dmg = tackle;
    f.slam_dmg = slam;
    // damage[0] the tackle (no move uses it), [1] SLAM.
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(Some(me), tackle));
    mo.damage.push(DamageInfo::normal(Some(me), slam));
    // this.powers.add(new SplitPower(this)): straight into the list (no ApplyPowerAction).
    let p = g.powers.alloc(split_power::new(me));
    g.mons.get_mut(r).c.powers.push(p);
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

/// `playSfx()` (:147-154): `MathUtils.random(1)` (unseeded) picks the sound key only; one
/// SFXAction either way.
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

impl MonsterClass for SlimeBoss {
    /// Everything the class creates (SplitPower, Slimed through MakeTempCardInDiscardAction,
    /// DamageAction, SFXAction, SetMoveAction, the split's actions and its two large slimes) is
    /// ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("SLAM", SLAM),
        ("PREP_SLAM", PREP_SLAM),
        ("SPLIT", SPLIT),
        ("STICKY", STICKY),
    ];

    /// The A0 `getMove` leaves (:169-174): only the first call sets a move (STICKY); `getMove`
    /// runs only from `init()`'s `rollMove` (nothing queues a RollMoveAction for it).
    const AI_LEAVES: &'static [&'static str] = &["first_turn_STICKY"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll:
    /// STICKY, `firstTurn` cleared; a later call would set nothing, and none comes); every later
    /// move is `takeTurn`'s own set, at once and without a draw, a fixed cycle; SPLIT has no
    /// successor ([`SlimeBoss::script_after`]). The trigger is public and deterministic: the hit
    /// that leaves it at half HP or below (`damage`: SPLIT with its intent at once, then a
    /// `SetMoveAction`).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()` (:104-145), with their arguments.
    /// STICKY: PREP_SLAM. PREP_SLAM: SLAM. SLAM: STICKY. SPLIT: it is gone (its `SuicideAction`
    /// is queued; the game sets SPLIT once more on the dying boss).
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            STICKY => abstract_monster::set_move_named(g, m, PREP_SLAM, Intent::Unknown),
            PREP_SLAM => {
                let base = g.mons.get(m).damage[1].base;
                abstract_monster::set_move_dmg(g, m, SLAM, Intent::Attack, base);
            }
            SLAM => abstract_monster::set_move_named(g, m, STICKY, Intent::StrongDebuff),
            _ => {}
        }
    }

    /// `takeTurn()` (:104-145). SLAM: `damage[1]` after the jump, the impact VFX and a Wait,
    /// then STICKY. PREP_SLAM: a SFXAction, a shout and a screen shake, then SLAM. SPLIT: the
    /// split queued (Spike Slime (L) at (-385, 20), then Acid Slime (L) at (120, -8)), then SPLIT
    /// set again at once, while the boss is still alive (its SuicideAction is only queued; the
    /// move is never taken). STICKY: three Slimed in the discard pile (five at A19), then
    /// PREP_SLAM.
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            SLAM => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateJump));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                abstract_monster::set_move_named(g, m, STICKY, Intent::StrongDebuff);
            }
            PREP_SLAM => {
                play_sfx(g);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Shout));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::ShakeScreen));
                let base = g.mons.get(m).damage[1].base;
                abstract_monster::set_move_dmg(g, m, SLAM, Intent::Attack, base);
            }
            SPLIT => {
                acid_slime_l::split(g, m, |g, k, hp| {
                    if k == 0 {
                        spike_slime_l::new_2(g, -385.0, 20.0, 0, hp)
                    } else {
                        acid_slime_l::new_2(g, 120.0, -8.0, 0, hp)
                    }
                });
                abstract_monster::set_move_named(g, m, SPLIT, Intent::Unknown);
            }
            STICKY => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                let n = if g.ascension_level >= 19 { 5 } else { 3 };
                // new Slimed(): the template, held only by the action.
                let tmpl = abstract_card::make_copy(CardId::Slimed, &mut g.ids);
                let c = g.cards.push(tmpl);
                let a = MakeTempCardInDiscardAction::new(c, n);
                add_to_bottom(g, Action::MakeTempCardInDiscard(a));
                abstract_monster::set_move_named(g, m, PREP_SLAM, Intent::Unknown);
            }
            _ => {}
        }
    }

    /// `damage(info)` (:157-166): `super.damage(info)`, then the large slimes' split trigger
    /// without a `splitTriggered` flag (a next move already SPLIT stops it;
    /// [`acid_slime_l::split_trigger`]; the same float compare, javap-checked).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
        // logger.info("SPLIT"): logging
        acid_slime_l::split_trigger(g, m, SPLIT, false);
    }

    /// `getMove(num)` (:169-174).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        if Self::f(g, m).first_turn {
            Self::f_mut(g, m).first_turn = false;
            cov_leaf!(g, ID, LEAF_FIRST_TURN_STICKY);
            abstract_monster::set_move_named(g, m, STICKY, Intent::StrongDebuff);
        }
    }

    /// `die()` (:177-194): `super.die()`; nothing more while a SpawnMonsterAction is queued;
    /// otherwise, at 0 HP, `onBossVictoryLogic()` (the shake, the rumble, the sound and the
    /// unlocks are cosmetic and profile). The split's SuicideAction calls `die(false)`, the base
    /// method, not this override.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        if g.am
            .actions
            .iter()
            .any(|a| matches!(a, Action::SpawnMonster(_)))
        {
            return;
        }
        if g.mons.get(m).c.hp <= 0 {
            abstract_monster::on_boss_victory_logic(g, m);
        }
    }

    /// Not Java: SPLIT's SpikeSlime_L and AcidSlime_L (:129-130), each splitting in turn.
    fn spawns() -> &'static [MonsterId] {
        &[MonsterId::SpikeSlimeL, MonsterId::AcidSlimeL]
    }

    // Overrides with no logic to port:
    //   usePreBattleAction (:93-101): the music and the boss-seen flag (audio and profile)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/exordium/SlimeBoss.java, J:actions/common/SpawnMonsterAction.java):
    //! the split's queue and its children while they are pending, the group after the split
    //! (smart positioning by `drawX`), and the full split tree (boss, two large and four medium
    //! slimes: seven monsters in a group `begin_group` sized for them). Lockstep compares the
    //! outcome at the next decision; these pin the steps in between.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, SpecRoom, start_combat};
    use crate::trace::TraceOpts;

    fn slime_boss(seed: i64) -> Game {
        let mut spec = CombatSpec::ironclad_starter(seed, EncounterId::SlimeBoss);
        spec.room = SpecRoom::of_encounter(EncounterId::SlimeBoss);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    /// :65-90, :169-174: 140 HP, a SplitPower, STICKY first.
    #[test]
    fn constructor_and_first_move() {
        let g = slime_boss(1);
        assert_eq!(g.mons.list.len(), 1);
        let mo = &g.mons.list[0];
        assert_eq!(
            (mo.id, mo.c.hp, mo.c.max_hp, mo.ty),
            (ID, 140, 140, EnemyType::Boss)
        );
        assert_eq!(mo.c.powers.len(), 1);
        assert_eq!(g.powers[mo.c.powers[0]].id, split_power::ID);
        assert_eq!((mo.next_move, mo.intent), (STICKY, Intent::StrongDebuff));
        assert!(!SlimeBoss::f(&g, mo.r).first_turn);
        assert_eq!(g.room.class, crate::rooms::RoomClass::MonsterRoomBoss);
    }

    /// :104-145 case 3, then SpawnMonsterAction, on the real path (the player ends the turn, the
    /// boss takes SPLIT from the monster queue): the children are built at once with the boss's
    /// current HP, held outside the list, and inserted around the boss by `drawX`: Spike Slime
    /// (L) at -385 to its left, Acid Slime (L) at 120 to its right. Then both large slimes split
    /// in one monster turn (four M slimes), and the group holds all seven within the capacity
    /// `getEncounter` reserved.
    #[test]
    fn the_split_tree() {
        let mut g = slime_boss(2);
        let boss = g.mons.list[0].r;
        let cap = g.mons.list.capacity();
        assert!(cap >= 7, "begin_group reserves the full split tree: {cap}");
        g.player.c.max_hp = 999;
        g.player.c.hp = 999;
        g.mons.get_mut(boss).c.hp = 70;
        g.mons.get_mut(boss).next_move = SPLIT;
        let n = g.am.actions.len();
        SlimeBoss::take_turn(&mut g, boss);
        assert_eq!(g.mons.pending.len(), 2);
        let kids: Vec<MonRef> = g.mons.pending.iter().map(|k| k.r).collect();
        let want = [MonsterId::SpikeSlimeL, MonsterId::AcidSlimeL];
        for (&r, id) in kids.iter().zip(want) {
            let kid = g.mons.get(r);
            assert_eq!((kid.id, kid.c.hp, kid.c.max_hp), (id, 70, 70));
        }
        assert_eq!(g.am.actions.len(), n + 9);

        // The real path, in a fresh combat: the monster queue takes the turn.
        let mut g = slime_boss(2);
        g.player.c.max_hp = 999;
        g.player.c.hp = 999;
        g.mons.get_mut(boss).c.hp = 70;
        g.mons.get_mut(boss).next_move = SPLIT;
        crate::input::apply_input(&mut g, crate::input::Input::End).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let ids: Vec<MonsterId> = g.mons.list.iter().map(|mo| mo.id).collect();
        assert_eq!(ids, [MonsterId::SpikeSlimeL, ID, MonsterId::AcidSlimeL]);
        assert!(g.mons.get(boss).c.is_dead);
        assert!(!g.room.cannot_lose && !g.room.is_battle_over);
        for mo in [&g.mons.list[0], &g.mons.list[2]] {
            assert_eq!(mo.c.hp, 70);
        }

        // Both large slimes split in the next monster turn: four M slimes, seven monsters.
        for k in [0, 2] {
            let r = g.mons.list[k].r;
            g.mons.get_mut(r).c.hp = 30;
            g.mons.get_mut(r).next_move = SPLIT;
        }
        crate::input::apply_input(&mut g, crate::input::Input::End).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        assert_eq!(g.mons.list.len(), 7);
        assert_eq!(g.mons.list.capacity(), cap, "no reallocation");
        let alive: Vec<MonsterId> = g
            .mons
            .list
            .iter()
            .filter(|mo| !mo.c.is_dead)
            .map(|mo| mo.id)
            .collect();
        assert_eq!(
            alive,
            [
                MonsterId::SpikeSlimeM,
                MonsterId::SpikeSlimeM,
                MonsterId::AcidSlimeM,
                MonsterId::AcidSlimeM,
            ]
        );
    }

    /// :157-166: at `(float) currentHealth <= (float) maxHealth / 2.0F` (70 of 140) the next move
    /// becomes SPLIT with its intent at once and a SetMoveAction to SPLIT is queued; while the
    /// next move is SPLIT nothing more happens (no `splitTriggered` flag).
    #[test]
    fn the_split_triggers_at_half_hp() {
        let mut g = slime_boss(3);
        let m = g.mons.list[0].r;
        g.mons.get_mut(m).c.hp = 72;
        let n = g.am.actions.len();
        let mut hit = DamageInfo::normal(Some(Creature::Player), 1);
        crate::monsters::damage(&mut g, m, &mut hit);
        assert_eq!(g.mons.get(m).c.hp, 71);
        assert_eq!(g.am.actions.len(), n);
        crate::monsters::damage(&mut g, m, &mut hit);
        let mo = g.mons.get(m);
        assert_eq!(
            (mo.c.hp, mo.next_move, mo.intent),
            (70, SPLIT, Intent::Unknown)
        );
        assert_eq!(g.am.actions.len(), n + 2);
        assert!(matches!(g.am.actions[n + 1], Action::SetMove(_)));
        crate::monsters::damage(&mut g, m, &mut hit);
        assert_eq!(g.am.actions.len(), n + 2);
    }
}
