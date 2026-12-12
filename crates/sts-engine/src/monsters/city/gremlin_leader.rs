//! Java: com/megacrit/cardcrawl/monsters/city/GremlinLeader.java (M5's first slice).
//!
//! The A3/A18 Strength and Block and the A8 HP are ported literally and verified by lockstep at
//! A0 and A20 (the spec's `ascension`). Rally is SummonGremlinAction (core); the minions' escape
//! when the leader dies is `die()`'s EscapeActions.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::escape_action::EscapeAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::summon_gremlin_action::{GremlinSlots, SummonGremlinAction};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{Power, PowerCtor, minion_power, strength_power};
use crate::{rng, site};

/// `GremlinLeader`.
pub struct GremlinLeader;

/// The generated id the class registers under (`MonsterId::GremlinLeader`).
pub const ID: MonsterId = MonsterId::GremlinLeader;

crate::java_fields! {
    /// J:monsters/city/GremlinLeader.java:36, 47-51. `gremlins` is public, an
    /// `AbstractMonster[3]` (canonical type `creatures`): the slots Rally fills; the other four
    /// are the move values (`STAB_DMG` and `STAB_AMT` are instance fields despite their names).
    pub struct Fields {
        gremlins: [Option<MonRef>; 3] = "gremlins",
        str_amt: i32 = "strAmt",
        block_amt: i32 = "blockAmt",
        stab_dmg: i32 = "STAB_DMG",
        stab_amt: i32 = "STAB_AMT",
    }
}

/// `POSX` (:37): the gremlin slots' x offsets (MonsterHelper's encounter and SummonGremlinAction
/// read them through `monster_helper::gremlin_leader_pos`).
pub const POSX: [f32; 3] = [-366.0, -170.0, -532.0];
/// `POSY` (:38).
pub const POSY: [f32; 3] = [-4.0, 6.0, 0.0];

/// `RALLY` (:39).
pub const RALLY: i8 = 2;
/// `ENCOURAGE` (:41).
pub const ENCOURAGE: i8 = 3;
/// `STAB` (:49).
pub const STAB: i8 = 4;

const LEAF_NONE_LT75_RALLY: usize = 0;
const LEAF_NONE_LT75_STAB_AFTER_RALLY: usize = 1;
const LEAF_NONE_GE75_STAB: usize = 2;
const LEAF_NONE_GE75_RALLY_AFTER_STAB: usize = 3;
const LEAF_ONE_LT50_RALLY: usize = 4;
const LEAF_ONE_LT50_REROLL_AFTER_RALLY: usize = 5;
const LEAF_ONE_LT80_ENCOURAGE: usize = 6;
const LEAF_ONE_LT80_STAB_AFTER_ENCOURAGE: usize = 7;
const LEAF_ONE_GE80_STAB: usize = 8;
const LEAF_ONE_GE80_REROLL_AFTER_STAB: usize = 9;
const LEAF_MANY_LT66_ENCOURAGE: usize = 10;
const LEAF_MANY_LT66_STAB_AFTER_ENCOURAGE: usize = 11;
const LEAF_MANY_GE66_STAB: usize = 12;
const LEAF_MANY_GE66_ENCOURAGE_AFTER_STAB: usize = 13;

/// `new GremlinLeader()` (:53-81); the monster joins the current group. `super(…, 148, …,
/// offsetX 35.0F, offsetY 0.0F)`; one `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:36, :50-51) run after `super(...)`, before the body:
    // `gremlins = new AbstractMonster[3]`, `STAB_DMG = 6`, `STAB_AMT = 3`.
    let ai = MonsterAi::GremlinLeader(Fields {
        gremlins: [None; 3],
        str_amt: 0,
        block_amt: 0,
        stab_dmg: 6,
        stab_amt: 3,
    });
    g.mons.push_new(r, ID, 148, 35.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Elite;
    // loadAnimation, the Idle track's MathUtils.random() time, the mix and time scale: cosmetic
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 145, 155);
    } else {
        abstract_monster::set_hp(g, r, 140, 148);
    }
    let (str_amt, block_amt) = if g.ascension_level >= 18 {
        (5, 10)
    } else if g.ascension_level >= 3 {
        (4, 6)
    } else {
        (3, 6)
    };
    let f = GremlinLeader::f_mut(g, r);
    f.str_amt = str_amt;
    f.block_amt = block_amt;
    let stab_dmg = f.stab_dmg;
    // dialogX/Y: text position
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), stab_dmg));
    r
}

/// The `gremlins` array, for SummonGremlinAction (Java hands it the array itself, :99-100).
fn gremlins(g: &mut Game, m: MonRef) -> &mut [Option<MonRef>; 3] {
    &mut GremlinLeader::f_mut(g, m).gremlins
}

/// `new MinionPower(m)` for SummonGremlinAction (:118 there); MinionPower takes no amount.
fn minion(owner: Creature, _amount: i32) -> Power {
    minion_power::new(owner)
}

/// `getEncourageQuote()` (:128-134): one `aiRng.random(0, 2)` picks the shout's text (display),
/// drawn before the ShoutAction is built.
fn get_encourage_quote(g: &mut Game) {
    rng!(
        g,
        AiRng.random_range(0, 2),
        site!("GremlinLeader#getEncourageQuote")
    );
}

/// `numAliveGremlins()` (:183-193): the list's monsters other than the leader that are not
/// dying (escaping ones count; dead ones are dying).
fn num_alive_gremlins(g: &Game, me: MonRef) -> i32 {
    g.mons
        .list
        .iter()
        .filter(|m| m.r != me && !m.c.is_dying)
        .count() as i32
}

/// `setMove(RALLY_NAME, 2, UNKNOWN)`; the name is display text.
fn set_rally(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_named(g, m, RALLY, Intent::Unknown);
}

/// `setMove(3, DEFEND_BUFF)`.
fn set_encourage(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_named(g, m, ENCOURAGE, Intent::DefendBuff);
}

/// `setMove(4, ATTACK, STAB_DMG, STAB_AMT, true)`: the fields, not `damage.get(0).base`.
fn set_stab(g: &mut Game, m: MonRef) {
    let f = GremlinLeader::f(g, m);
    let (dmg, amt) = (f.stab_dmg, f.stab_amt);
    abstract_monster::set_move(g, m, STAB, Intent::Attack, dmg, amt, true);
}

impl MonsterClass for GremlinLeader {
    /// Everything the class creates (MinionPower, StrengthPower, SummonGremlinAction and the
    /// gremlins, ApplyPowerAction, GainBlockAction, DamageAction, EscapeAction,
    /// ChangeStateAction, RollMoveAction, the Shout and Wait placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("RALLY", RALLY), ("ENCOURAGE", ENCOURAGE), ("STAB", STAB)];

    /// The A0 `getMove` leaves, in source order (:138-180), by the number of living gremlins
    /// (none, one, more). The two rerolls draw again and land on another leaf. Two leaves are
    /// unreachable in a game (unit tests pin them): `none_lt75_stab_after_rally` and
    /// `one_lt50_reroll_after_rally` need RALLY as the last move with at most one gremlin alive,
    /// but the only roll after a Rally is its own RollMoveAction, queued behind the two
    /// summons, which list two living gremlins by then (`init()`'s first roll has no history).
    const AI_LEAVES: &'static [&'static str] = &[
        "none_lt75_rally",
        "none_lt75_stab_after_rally",
        "none_ge75_stab",
        "none_ge75_rally_after_stab",
        "one_lt50_rally",
        "one_lt50_reroll_after_rally",
        "one_lt80_encourage",
        "one_lt80_stab_after_encourage",
        "one_ge80_stab",
        "one_ge80_reroll_after_stab",
        "many_lt66_encourage",
        "many_lt66_stab_after_encourage",
        "many_ge66_stab",
        "many_ge66_encourage_after_stab",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it reads the other monsters (`numAliveGremlins`) and rerolls (the helper). `takeTurn`
    /// always queues the roll and changes no field the script reads, but its Rally adds gremlins
    /// before that roll: [`GremlinLeader::script_after`].
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): RALLY's two `SummonGremlinAction`s (:99-100) each fill the
    /// first slot that is empty or holds a dying gremlin, and the new gremlins are in the list
    /// before the turn's `RollMoveAction` runs: `getMove` then counts them, here through the
    /// probe's hint. Every move is followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == RALLY {
            let free = Self::f(g, m)
                .gremlins
                .iter()
                .filter(|s| s.is_none_or(|r| g.mons.get(r).c.is_dying))
                .count();
            crate::move_dist::set_hint(g, free.min(2) as i32);
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:84-92): the slots become the list's first two monsters and null;
    /// then, for each slot (an enhanced-for over the array, the null one included),
    /// `ApplyPowerAction(m, m, new MinionPower(this))`: the power's owner is the leader, and the
    /// third action has a null target (it does nothing when it runs). The three-argument form:
    /// stack amount = the power's amount (-1).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let first = g.mons.ref_at(0);
        let second = g.mons.ref_at(1);
        Self::f_mut(g, m).gremlins = [first, second, None];
        let slots = Self::f(g, m).gremlins;
        for s in slots {
            let target = s.map(Creature::Monster);
            let p = minion_power::new(Creature::Monster(m));
            let stack = p.amount;
            let a = ApplyPowerAction::new(g, target, target, p, stack);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    /// `takeTurn()` (:95-126). RALLY: the "CALL" state and two SummonGremlinActions (each
    /// constructor picks its slot and gremlin now). ENCOURAGE: the shout (its quote's `aiRng`
    /// draw, then the placeholder), then over the list (an enhanced-for: the body only queues)
    /// Strength for the leader, and Strength and Block for every other monster not dying. STAB:
    /// the "ATTACK" state, a Wait and three DamageActions with `damage.get(0)` (their
    /// `superFast` flag is display). Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            RALLY => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "CALL")));
                for _ in 0..2 {
                    let slots = GremlinSlots {
                        leader: m,
                        get: gremlins,
                    };
                    let a = SummonGremlinAction::new(g, slots, PowerCtor(minion));
                    add_to_bottom(g, Action::SummonGremlin(a));
                }
            }
            ENCOURAGE => {
                get_encourage_quote(g);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Shout));
                let (str_amt, block_amt) = {
                    let f = Self::f(g, m);
                    (f.str_amt, f.block_amt)
                };
                let mut mi = 0;
                while let Some(o) = g.mons.ref_at(mi) {
                    let cme_len = g.mons.list.len();
                    mi += 1;
                    let other = Creature::Monster(o);
                    if o == m {
                        let p = strength_power::new(other, str_amt);
                        let a = ApplyPowerAction::new(g, Some(other), Some(me), p, str_amt);
                        add_to_bottom(g, Action::ApplyPower(a));
                    } else if !g.mons.get(o).c.is_dying {
                        let p = strength_power::new(other, str_amt);
                        let a = ApplyPowerAction::new(g, Some(other), Some(me), p, str_amt);
                        add_to_bottom(g, Action::ApplyPower(a));
                        let a = GainBlockAction::new(Some(other), Some(me), block_amt);
                        add_to_bottom(g, Action::GainBlock(a));
                    }
                    crate::cme_guard!(cme_len, g.mons.list.len(), mi);
                }
            }
            STAB => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                // WaitAction(0.5F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                for _ in 0..3 {
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 0 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:137-181). The rerolls (`getMove(aiRng.random(50, 99))` after a Rally,
    /// `getMove(aiRng.random(0, 80))` after a Stab, with one gremlin alive) recurse.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        // Not Java: `+ hint`, the gremlins a hypothetical Rally adds (`crate::move_dist`; 0 in
        // every real call).
        let alive = num_alive_gremlins(g, m) + crate::move_dist::hint(g);
        if alive == 0 {
            if num < 75 {
                if !abstract_monster::last_move(g, m, RALLY) {
                    cov_leaf!(g, ID, LEAF_NONE_LT75_RALLY);
                    set_rally(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_NONE_LT75_STAB_AFTER_RALLY);
                    set_stab(g, m);
                }
            } else if !abstract_monster::last_move(g, m, STAB) {
                cov_leaf!(g, ID, LEAF_NONE_GE75_STAB);
                set_stab(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_NONE_GE75_RALLY_AFTER_STAB);
                set_rally(g, m);
            }
        } else if alive < 2 {
            if num < 50 {
                if !abstract_monster::last_move(g, m, RALLY) {
                    cov_leaf!(g, ID, LEAF_ONE_LT50_RALLY);
                    set_rally(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_ONE_LT50_REROLL_AFTER_RALLY);
                    abstract_monster::get_move_random_range(
                        g,
                        m,
                        50,
                        99,
                        site!("GremlinLeader#getMove"),
                    );
                }
            } else if num < 80 {
                if !abstract_monster::last_move(g, m, ENCOURAGE) {
                    cov_leaf!(g, ID, LEAF_ONE_LT80_ENCOURAGE);
                    set_encourage(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_ONE_LT80_STAB_AFTER_ENCOURAGE);
                    set_stab(g, m);
                }
            } else if !abstract_monster::last_move(g, m, STAB) {
                cov_leaf!(g, ID, LEAF_ONE_GE80_STAB);
                set_stab(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_ONE_GE80_REROLL_AFTER_STAB);
                abstract_monster::get_move_random_range(
                    g,
                    m,
                    0,
                    80,
                    site!("GremlinLeader#getMove"),
                );
            }
        } else if alive > 1 {
            if num < 66 {
                if !abstract_monster::last_move(g, m, ENCOURAGE) {
                    cov_leaf!(g, ID, LEAF_MANY_LT66_ENCOURAGE);
                    set_encourage(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_MANY_LT66_STAB_AFTER_ENCOURAGE);
                    set_stab(g, m);
                }
            } else if !abstract_monster::last_move(g, m, STAB) {
                cov_leaf!(g, ID, LEAF_MANY_GE66_STAB);
                set_stab(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_MANY_GE66_ENCOURAGE_AFTER_STAB);
                set_encourage(g, m);
            }
        }
    }

    /// `changeState(stateName)` (:196-206): "ATTACK" and "CALL" play animations only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:209-215): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `die()` (:218-238): `super.die()`, then over the room's list (two enhanced-fors whose
    /// bodies only queue) a ShoutAction for every monster not dying (the first and the rest say
    /// different lines: display), then an EscapeAction for each of them.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        let mut mi = 0;
        while let Some(o) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            if !g.mons.get(o).c.is_dying {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Shout));
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
        let mut mi = 0;
        while let Some(o) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            if !g.mons.get(o).c.is_dying {
                add_to_bottom(g, Action::Escape(EscapeAction::new(o)));
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    /// Rally's gremlins (SummonGremlinAction), one entry per gremlin whose lists the combat's
    /// reset path reserves: one Rally, as for any respawner.
    fn spawns() -> &'static [MonsterId] {
        &[MonsterId::GremlinWarrior, MonsterId::GremlinWarrior]
    }

    /// Rally can repeat without bound, the dead gremlins staying listed (J:monsters/city/
    /// GremlinLeader.java:97-101; SummonGremlinAction.java:46-54 refills a dying slot).
    fn respawns_without_bound() -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Gremlin Leader combat at its first decision (the pre-battle actions have run).
    fn leader(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(9, EncounterId::GremlinLeader);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[2].r;
        (g, r)
    }

    /// Java-cited (J:monsters/city/GremlinLeader.java:53-81, :84-92; MonsterHelper.java:414-421):
    /// two gremlins then the leader; ELITE; the A3/A8/A18 values; after the pre-battle actions
    /// the slots hold the first two monsters, and both gremlins are Minions.
    #[test]
    fn encounter_and_constructor() {
        for (asc, hp, amts) in [
            (0, 140..=148, (3, 6)),
            (3, 140..=148, (4, 6)),
            (8, 145..=155, (4, 6)),
            (18, 145..=155, (5, 10)),
        ] {
            let (g, r) = leader(asc);
            assert_eq!(g.mons.list.len(), 3);
            let mo = g.mons.get(r);
            assert_eq!((mo.id, mo.ty), (ID, EnemyType::Elite));
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            let f = GremlinLeader::f(&g, r);
            assert_eq!((f.str_amt, f.block_amt), amts, "A{asc}");
            assert_eq!((f.stab_dmg, f.stab_amt), (6, 3));
            assert_eq!(
                f.gremlins,
                [Some(g.mons.list[0].r), Some(g.mons.list[1].r), None]
            );
            for k in 0..2 {
                let gr = Creature::Monster(g.mons.list[k].r);
                assert!(crate::creature::has_power(&g, gr, PowerId::Minion));
            }
            assert!(!crate::creature::has_power(
                &g,
                Creature::Monster(r),
                PowerId::Minion
            ));
        }
    }

    /// :137-181, the leaves a game cannot reach (the AI_LEAVES comment): with no gremlin alive
    /// after a Rally, Stab below 75; with one, the reroll draws `aiRng.random(50, 99)` once and
    /// lands at 50 or above (Encourage, or Stab).
    #[test]
    fn get_move_after_rally_with_few_alive() {
        let (mut g, m) = leader(0);
        for k in 0..2 {
            g.mons.list[k].c.is_dying = true;
        }
        g.mons.get_mut(m).move_history.clear();
        g.mons.get_mut(m).move_history.push(RALLY);
        GremlinLeader::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, STAB);
        g.mons.list[0].c.is_dying = false;
        g.mons.get_mut(m).move_history.push(RALLY);
        let counter = g.rng.ai.counter;
        GremlinLeader::get_move(&mut g, m, 10);
        assert_eq!(g.rng.ai.counter, counter + 1);
        let mv = g.mons.get(m).move_.unwrap().next_move;
        assert!(mv == ENCOURAGE || mv == STAB, "{mv}");
    }

    /// :137-181 with no gremlin alive: Rally below 75 (not twice in a row), else Stab (not twice).
    #[test]
    fn get_move_alone() {
        let (mut g, m) = leader(0);
        for k in 0..2 {
            g.mons.list[k].c.is_dying = true;
        }
        g.mons.get_mut(m).move_history.clear();
        GremlinLeader::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, RALLY);
        GremlinLeader::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, STAB);
        GremlinLeader::get_move(&mut g, m, 90);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, RALLY);
    }
}
