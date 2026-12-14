//! Java: com/megacrit/cardcrawl/monsters/city/TheCollector.java (M5, a City boss).
//!
//! The A4 damage and Strength, the A9 HP and Block and the A19 Strength, Mega Debuff and Buff
//! Block are ported literally and verified by lockstep at A0 and A20 (the spec's `ascension`).
//! The first move spawns two Torch Heads (minions) into `enemySlots` 1 and 2; Revive refills
//! every slot whose Torch Head is dying, as often as it is rolled, the dead staying listed
//! ([`MonsterClass::respawns_without_bound`]); the Collector's death kills the rest.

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
use crate::canonical::fields::{CREATURE_MAP_KEYS, CreatureMap};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::MonsterId;
use crate::monsters::city::torch_head;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{
    Power, PowerCtor, frail_power, minion_power, strength_power, vulnerable_power, weak_power,
};

/// `TheCollector`.
pub struct TheCollector;

/// The generated id the class registers under (`MonsterId::TheCollector`).
pub const ID: MonsterId = MonsterId::TheCollector;

crate::java_fields! {
    /// J:monsters/city/TheCollector.java:52-63. `enemySlots` (canonical type `creature_map`):
    /// the Torch Head in each slot, 1 and 2 (the map is empty until the first SPAWN).
    pub struct Fields {
        rake_dmg: i32 = "rakeDmg",
        str_amt: i32 = "strAmt",
        block_amt: i32 = "blockAmt",
        mega_debuff_amt: i32 = "megaDebuffAmt",
        turns_taken: i32 = "turnsTaken",
        spawn_x: f32 = "spawnX",
        ult_used: bool = "ultUsed",
        initial_spawn: bool = "initialSpawn",
        enemy_slots: CreatureMap = "enemySlots",
    }
}

// Fields the oracle gate's `UNDECLARED_ALLOWED` (xtask/src/oracle_gate.rs) lists,
// with its reason, so not declared:
//   fireTimer: float

/// `SPAWN` (:64).
pub const SPAWN: i8 = 1;
/// `FIREBALL` (:65).
pub const FIREBALL: i8 = 2;
/// `BUFF` (:66).
pub const BUFF: i8 = 3;
/// `MEGA_DEBUFF` (:67).
pub const MEGA_DEBUFF: i8 = 4;
/// `REVIVE` (:68).
pub const REVIVE: i8 = 5;

const LEAF_INITIAL_SPAWN: usize = 0;
const LEAF_TURN3_MEGA_DEBUFF: usize = 1;
const LEAF_LE25_REVIVE: usize = 2;
const LEAF_LE70_FIREBALL: usize = 3;
const LEAF_BUFF: usize = 4;
const LEAF_FIREBALL_AFTER_BUFF: usize = 5;

/// `new TheCollector()` (:70-101); the monster joins the current group. `super(…, 282, …,
/// offsetX 60.0F, offsetY 135.0F)`; one `monsterHpRng` draw (`setHp(hp)` = `setHp(hp, hp)`).
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:57-63) run after `super(...)`; the four move values have none.
    let ai = MonsterAi::TheCollector(Fields {
        rake_dmg: 0,
        str_amt: 0,
        block_amt: 0,
        mega_debuff_amt: 0,
        turns_taken: 0,
        spawn_x: -100.0,
        ult_used: false,
        initial_spawn: true,
        enemy_slots: CreatureMap::default(),
    });
    g.mons.push_new(r, ID, 282, 60.0, ai);
    // dialogX/Y: text position
    g.mons.get_mut(r).ty = EnemyType::Boss;
    let block_amt = if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 300, 300);
        18
    } else {
        abstract_monster::set_hp(g, r, 282, 282);
        15
    };
    let (rake_dmg, str_amt, mega_debuff_amt) = if g.ascension_level >= 19 {
        (21, 5, 5)
    } else if g.ascension_level >= 4 {
        (21, 4, 3)
    } else {
        (18, 3, 3)
    };
    let f = TheCollector::f_mut(g, r);
    f.block_amt = block_amt;
    f.rake_dmg = rake_dmg;
    f.str_amt = str_amt;
    f.mega_debuff_amt = mega_debuff_amt;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), rake_dmg));
    // loadAnimation, the idle track's MathUtils.random() time: cosmetic
    r
}

/// `new MinionPower(m)` for SpawnMonsterAction (J:actions/common/SpawnMonsterAction.java:67);
/// MinionPower takes no amount.
fn minion(owner: Creature, _amount: i32) -> Power {
    minion_power::new(owner)
}

/// `new TorchHead(this.spawnX + -185.0F * key, MathUtils.random(-5.0F, 25.0F))` (:116, :162):
/// the float arithmetic in Java's order. The y feeds only `drawY`, which no logic reads and the
/// dump never writes, so the port passes the range's start (the `MathUtils` draw itself is
/// display-only randomness the engine does not model). The new Torch Head is pending (Java
/// builds it as SpawnMonsterAction's argument).
fn new_torch_head(g: &mut Game, m: MonRef, key: i32) -> MonRef {
    let x = TheCollector::f(g, m).spawn_x + -185.0f32 * key as f32;
    let t = torch_head::new(g, x, -5.0);
    g.mons.detach(t);
    t
}

/// `isMinionDead()` (:196-204): whether a slot's Torch Head is dying.
fn is_minion_dead(g: &Game, m: MonRef) -> bool {
    TheCollector::f(g, m)
        .enemy_slots
        .iter()
        .any(|(_, t)| g.mons.get(t).c.is_dying)
}

impl MonsterClass for TheCollector {
    /// Everything the class creates (the Torch Heads, MinionPower through SpawnMonsterAction,
    /// StrengthPower, WeakPower, VulnerablePower, FrailPower, DamageAction, GainBlockAction,
    /// ApplyPowerAction, SFXAction, SuicideAction, HideHealthBarAction, RollMoveAction, the
    /// Talk and VFX placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("SPAWN", SPAWN),
        ("FIREBALL", FIREBALL),
        ("BUFF", BUFF),
        ("MEGA_DEBUFF", MEGA_DEBUFF),
        ("REVIVE", REVIVE),
    ];

    /// The A0 `getMove` leaves, in source order (:178-194).
    const AI_LEAVES: &'static [&'static str] = &[
        "initial_spawn",
        "turn3_mega_debuff",
        "le25_revive",
        "le70_fireball",
        "buff",
        "fireball_after_buff",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing inside, writes no field and reads the history, `initialSpawn`,
    /// `turnsTaken`, `ultUsed` and its slots' Torch Heads (`isMinionDead`: one of them dying).
    /// `takeTurn` moves the three fields and always queues the roll:
    /// [`TheCollector::script_after`]. Its summons need no hint: SPAWN fills slots that were
    /// empty (no minion dead before, none after), and REVIVE's refill is read by no branch,
    /// since the only one that reads the slots is closed by `lastMove(REVIVE)`. The move after
    /// the current one is a forecast in one respect: the slots are read as they stand, and the
    /// player can kill a Torch Head before the roll.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): what `takeTurn()` (:112-175) changes for the script: SPAWN
    /// clears `initialSpawn` (:122), MEGA_DEBUFF sets `ultUsed` (:157), and every move counts
    /// `turnsTaken` up (:173) before the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        let f = Self::f_mut(g, m);
        match a.next_move {
            SPAWN => f.initial_spawn = false,
            MEGA_DEBUFF => f.ult_used = true,
            _ => {}
        }
        f.turns_taken += 1;
        crate::move_dist::then_roll(g, m);
    }

    /// `takeTurn()` (:112-175). SPAWN: for slots 1 and 2, a Torch Head built now (its two
    /// `monsterHpRng` draws), a SFXAction, its minion SpawnMonsterAction, then the slot's `put`;
    /// `initialSpawn` false. FIREBALL: the DamageAction with `damage.get(0)`. BUFF: Block
    /// (`blockAmt`, plus 5 from A19), then over the room's list (an enhanced-for whose body only
    /// queues) Strength `strAmt` for every monster neither dead, dying nor escaping, the
    /// Collector included. MEGA_DEBUFF: the Talk, a SFXAction, the curse VFX, then Weak,
    /// Vulnerable and Frail `megaDebuffAmt` on the player; `ultUsed`. REVIVE: over the slots in
    /// the map's order (ascending key), a dying Torch Head is replaced by a new one (built, put,
    /// then its SpawnMonsterAction: a `put` on a present key is no structural change, so the
    /// iteration goes on). Then `turnsTaken++` and the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let player = Creature::Player;
        match g.mons.get(m).next_move {
            SPAWN => {
                for i in 1..3 {
                    let t = new_torch_head(g, m, i);
                    add_to_bottom(g, Action::Sfx(SfxAction::new()));
                    let a = SpawnMonsterAction::new(t, Some(PowerCtor(minion)));
                    add_to_bottom(g, Action::SpawnMonster(a));
                    Self::f_mut(g, m).enemy_slots.put(i, t);
                }
                Self::f_mut(g, m).initial_spawn = false;
            }
            FIREBALL => {
                let a =
                    DamageAction::new(g, Some(player), DamageInfoRef::MonsterMove { m, idx: 0 });
                add_to_bottom(g, Action::Damage(a));
            }
            BUFF => {
                let (block_amt, str_amt) = {
                    let f = Self::f(g, m);
                    (f.block_amt, f.str_amt)
                };
                let block = if g.ascension_level >= 19 {
                    block_amt + 5
                } else {
                    block_amt
                };
                add_to_bottom(
                    g,
                    Action::GainBlock(GainBlockAction::new(Some(me), Some(me), block)),
                );
                let mut mi = 0;
                while let Some(o) = g.mons.ref_at(mi) {
                    let cme_len = g.mons.list.len();
                    mi += 1;
                    let c = &g.mons.get(o).c;
                    if !c.is_dead && !c.is_dying && !c.is_escaping {
                        let other = Creature::Monster(o);
                        let p = strength_power::new(other, str_amt);
                        let a = ApplyPowerAction::new(g, Some(other), Some(me), p, str_amt);
                        add_to_bottom(g, Action::ApplyPower(a));
                    }
                    crate::cme_guard!(cme_len, g.mons.list.len(), mi);
                }
            }
            MEGA_DEBUFF => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let amt = Self::f(g, m).mega_debuff_amt;
                let p = weak_power::new(player, amt, true);
                let a = ApplyPowerAction::new(g, Some(player), Some(me), p, amt);
                add_to_bottom(g, Action::ApplyPower(a));
                let p = vulnerable_power::new(g, player, amt, true);
                let a = ApplyPowerAction::new(g, Some(player), Some(me), p, amt);
                add_to_bottom(g, Action::ApplyPower(a));
                let p = frail_power::new(player, amt, true);
                let a = ApplyPowerAction::new(g, Some(player), Some(me), p, amt);
                add_to_bottom(g, Action::ApplyPower(a));
                Self::f_mut(g, m).ult_used = true;
            }
            REVIVE => {
                for key in 0..CREATURE_MAP_KEYS as i32 {
                    let Some(t) = Self::f(g, m).enemy_slots.get(key) else {
                        continue;
                    };
                    if g.mons.get(t).c.is_dying {
                        let n = new_torch_head(g, m, key);
                        Self::f_mut(g, m).enemy_slots.put(key, n);
                        let a = SpawnMonsterAction::new(n, Some(PowerCtor(minion)));
                        add_to_bottom(g, Action::SpawnMonster(a));
                    }
                }
            }
            // logger.info("ERROR: Default Take Turn was called on …"): logging
            _ => {}
        }
        Self::f_mut(g, m).turns_taken += 1;
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:178-194). SPAWN until the first spawn; then MEGA_DEBUFF once three turns
    /// are taken; REVIVE at 25 or below with a slot's Torch Head dying, not twice running;
    /// FIREBALL at 70 or below, not three times running; else BUFF, not twice running (FIREBALL
    /// then).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let (initial_spawn, turns_taken, ult_used) = {
            let f = Self::f(g, m);
            (f.initial_spawn, f.turns_taken, f.ult_used)
        };
        if initial_spawn {
            cov_leaf!(g, ID, LEAF_INITIAL_SPAWN);
            abstract_monster::set_move_named(g, m, SPAWN, Intent::Unknown);
        } else if turns_taken >= 3 && !ult_used {
            cov_leaf!(g, ID, LEAF_TURN3_MEGA_DEBUFF);
            abstract_monster::set_move_named(g, m, MEGA_DEBUFF, Intent::StrongDebuff);
        } else if num <= 25 && is_minion_dead(g, m) && !abstract_monster::last_move(g, m, REVIVE) {
            cov_leaf!(g, ID, LEAF_LE25_REVIVE);
            abstract_monster::set_move_named(g, m, REVIVE, Intent::Unknown);
        } else if num <= 70 && !abstract_monster::last_two_moves(g, m, FIREBALL) {
            cov_leaf!(g, ID, LEAF_LE70_FIREBALL);
            let base = g.mons.get(m).damage[0].base;
            abstract_monster::set_move_dmg(g, m, FIREBALL, Intent::Attack, base);
        } else if !abstract_monster::last_move(g, m, BUFF) {
            cov_leaf!(g, ID, LEAF_BUFF);
            abstract_monster::set_move_named(g, m, BUFF, Intent::DefendBuff);
        } else {
            cov_leaf!(g, ID, LEAF_FIREBALL_AFTER_BUFF);
            let base = g.mons.get(m).damage[0].base;
            abstract_monster::set_move_dmg(g, m, FIREBALL, Intent::Attack, base);
        }
    }

    /// `die()` (:239-256): `super.die()`, `onBossVictoryLogic()`, then over the room's list (an
    /// enhanced-for whose body only queues) for every monster neither dead nor dying, at the
    /// top: HideHealthBarAction, SuicideAction (relics triggered), the flame VFX, so each
    /// monster's three run VFX, Suicide, HideHealthBar, the last monster's first. The shake, the
    /// rumble, `deathTimer += 1.5F` (the death timer R-DEATH replaces) and the unlocks are
    /// cosmetic and profile.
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

    /// The first SPAWN's two Torch Heads and one REVIVE's two: the reset path reserves those;
    /// later revives build their lists on the decision path (counted apart by the allocation
    /// gates, [`MonsterClass::respawns_without_bound`]).
    fn spawns() -> &'static [MonsterId] {
        &[
            MonsterId::TorchHead,
            MonsterId::TorchHead,
            MonsterId::TorchHead,
            MonsterId::TorchHead,
        ]
    }

    /// REVIVE can repeat without bound, the dead Torch Heads staying listed (J:monsters/city/
    /// TheCollector.java:159-167, 183-184).
    fn respawns_without_bound() -> bool {
        true
    }

    // Overrides with no logic to port:
    //   usePreBattleAction (:104-109): the music, the ambiance and the boss-seen flag (audio and
    //     profile)
    //   update (:207-236): `super.update()` (the frame's base update), then `fireTimer`, paced by
    //     `getDeltaTime`, spawning the eye and staff fire effects: render
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/city/TheCollector.java; MonsterHelper.java:436-437).

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, SpecRoom, start_combat};
    use crate::trace::TraceOpts;

    /// A Collector fight at its first decision.
    fn collector(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(31, EncounterId::Collector);
        spec.act = 2;
        spec.floor = 33;
        spec.room = SpecRoom::Boss;
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    fn next(g: &Game, m: MonRef) -> i8 {
        g.mons.get(m).move_.unwrap().next_move
    }

    /// Runs the queued actions in order, each to the end (no decision comes between them).
    fn drain(g: &mut Game) {
        while let Some(mut a) = g.am.actions.pop_front() {
            while !a.is_done() {
                a.update(g);
            }
        }
    }

    /// :70-101: BOSS, the A4/A9/A19 values, an empty slot map, SPAWN first.
    #[test]
    fn constructor() {
        for (asc, hp, vals) in [
            (0, 282, (18, 3, 15, 3)),
            (4, 282, (21, 4, 15, 3)),
            (9, 300, (21, 4, 18, 3)),
            (19, 300, (21, 5, 18, 5)),
        ] {
            let (g, r) = collector(asc);
            let mo = g.mons.get(r);
            assert_eq!((mo.id, mo.ty, mo.c.max_hp), (ID, EnemyType::Boss, hp));
            let f = TheCollector::f(&g, r);
            assert_eq!(
                (f.rake_dmg, f.str_amt, f.block_amt, f.mega_debuff_amt),
                vals,
                "A{asc}"
            );
            assert_eq!(f.enemy_slots, CreatureMap::default());
            assert_eq!((f.spawn_x, f.turns_taken), (-100.0, 0));
            assert_eq!(mo.next_move, SPAWN);
        }
    }

    /// :112-123 then SpawnMonsterAction's smart positioning: the two Torch Heads at x = -285
    /// and -470 go left of the Collector (slot 2's leftmost), are minions, and fill slots 1 and
    /// 2 at once (pending until their actions run).
    #[test]
    fn spawn_fills_both_slots() {
        let (mut g, r) = collector(0);
        TheCollector::take_turn(&mut g, r);
        let f = TheCollector::f(&g, r);
        let (t1, t2) = (f.enemy_slots.get(1).unwrap(), f.enemy_slots.get(2).unwrap());
        assert!(!f.initial_spawn && f.turns_taken == 1);
        assert!(g.mons.is_pending(t1) && g.mons.is_pending(t2));
        drain(&mut g);
        let ids: Vec<MonRef> = g.mons.list.iter().map(|m| m.r).collect();
        assert_eq!(ids, vec![t2, t1, r]);
        for t in [t1, t2] {
            assert_eq!(g.mons.get(t).id, MonsterId::TorchHead);
            assert!(crate::creature::has_power(
                &g,
                Creature::Monster(t),
                crate::generated::ids::PowerId::Minion
            ));
        }
    }

    /// :178-194: SPAWN first; MEGA_DEBUFF at three turns taken until used; REVIVE (≤ 25) only
    /// with a dying Torch Head and not twice running; FIREBALL (≤ 70) not three times running;
    /// BUFF not twice running.
    #[test]
    fn get_move_leaves() {
        let (mut g, r) = collector(0);
        TheCollector::take_turn(&mut g, r);
        drain(&mut g);
        g.mons.get_mut(r).move_history.clear();
        let t1 = TheCollector::f(&g, r).enemy_slots.get(1).unwrap();
        let roll = |g: &mut Game, num| {
            TheCollector::get_move(g, r, num);
            next(g, r)
        };
        assert_eq!(roll(&mut g, 10), FIREBALL, "no Torch Head dying");
        assert_eq!(roll(&mut g, 10), FIREBALL);
        assert_eq!(roll(&mut g, 10), BUFF, "Fireball twice running");
        assert_eq!(roll(&mut g, 99), FIREBALL, "Buff twice running");
        g.mons.get_mut(t1).c.is_dying = true;
        assert_eq!(roll(&mut g, 25), REVIVE);
        assert_eq!(roll(&mut g, 25), FIREBALL, "Revive twice running");
        TheCollector::f_mut(&mut g, r).turns_taken = 3;
        assert_eq!(roll(&mut g, 25), MEGA_DEBUFF);
        TheCollector::f_mut(&mut g, r).ult_used = true;
        assert_eq!(roll(&mut g, 25), REVIVE);
    }

    /// :159-167: REVIVE replaces only the dying slot's Torch Head (the map keeps both keys) and
    /// queues one minion SpawnMonsterAction; the dead one stays listed.
    #[test]
    fn revive_refills_the_dying_slot() {
        let (mut g, r) = collector(0);
        TheCollector::take_turn(&mut g, r);
        drain(&mut g);
        let (t1, t2) = {
            let f = TheCollector::f(&g, r);
            (f.enemy_slots.get(1).unwrap(), f.enemy_slots.get(2).unwrap())
        };
        g.mons.get_mut(t2).c.is_dying = true;
        g.mons.get_mut(r).next_move = REVIVE;
        g.am.actions.clear();
        let n = g.rng.monster_hp.counter;
        TheCollector::take_turn(&mut g, r);
        assert_eq!(g.rng.monster_hp.counter, n + 2, "one Torch Head built");
        let f = TheCollector::f(&g, r);
        assert_eq!(f.enemy_slots.get(1), Some(t1));
        let t3 = f.enemy_slots.get(2).unwrap();
        assert!(t3 != t2 && g.mons.is_pending(t3));
        let spawns =
            g.am.actions
                .iter()
                .filter(|a| matches!(a, Action::SpawnMonster(s) if s.m == t3 && s.minion.is_some()))
                .count();
        assert_eq!(spawns, 1);
        assert!(g.mons.position(t2).is_some());
    }
}
