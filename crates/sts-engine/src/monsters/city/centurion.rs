//! Java: com/megacrit/cardcrawl/monsters/city/Centurion.java (M5 track MC).
//!
//! The A2 damage, A7 HP and A17 Protect block are ported literally and verified by lockstep at
//! A0 and A20 (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::gain_block_random_monster_action::GainBlockRandomMonsterAction;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};

/// `Centurion`.
pub struct Centurion;

/// The generated id the class registers under (`MonsterId::Centurion`).
pub const ID: MonsterId = MonsterId::Centurion;

crate::java_fields! {
    /// J:monsters/city/Centurion.java:34-39. `BLOCK_AMOUNT` and `A_17_BLOCK_AMOUNT` are instance
    /// fields despite their names (initialised to 15 and 20).
    pub struct Fields {
        slash_dmg: i32 = "slashDmg",
        fury_dmg: i32 = "furyDmg",
        fury_hits: i32 = "furyHits",
        block_amount: i32 = "blockAmount",
        block_amount_2: i32 = "BLOCK_AMOUNT",
        a_17_block_amount: i32 = "A_17_BLOCK_AMOUNT",
    }
}

/// `SLASH` (:40).
pub const SLASH: i8 = 1;
/// `PROTECT` (:41).
pub const PROTECT: i8 = 2;
/// `FURY` (:42).
pub const FURY: i8 = 3;

const LEAF_GE65_PROTECT: usize = 0;
const LEAF_GE65_FURY_ALONE: usize = 1;
const LEAF_SLASH: usize = 2;
const LEAF_PROTECT_AFTER_TWO_SLASHES: usize = 3;
const LEAF_FURY_AFTER_TWO_SLASHES_ALONE: usize = 4;

/// `new Centurion(x, y)` (:44-75); the monster joins the current group. `super(…, 80, …)`; one
/// `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:38-39) run after `super(...)`, before the body: `BLOCK_AMOUNT =
    // 15`, `A_17_BLOCK_AMOUNT = 20`; the others have none.
    let ai = MonsterAi::Centurion(Fields {
        slash_dmg: 0,
        fury_dmg: 0,
        fury_hits: 0,
        block_amount: 0,
        block_amount_2: 15,
        a_17_block_amount: 20,
    });
    g.mons.push_new(r, ID, 80, x, ai);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 78, 83);
    } else {
        abstract_monster::set_hp(g, r, 76, 80);
    }
    let asc = g.ascension_level;
    let f = Centurion::f_mut(g, r);
    f.block_amount = if asc >= 17 {
        f.a_17_block_amount
    } else {
        f.block_amount_2
    };
    let (slash_dmg, fury_dmg, fury_hits) = if asc >= 2 { (14, 7, 3) } else { (12, 6, 3) };
    f.slash_dmg = slash_dmg;
    f.fury_dmg = fury_dmg;
    f.fury_hits = fury_hits;
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), slash_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), fury_dmg));
    // loadAnimation, the Idle track's MathUtils.random() time, the mix and time scale: cosmetic
    r
}

/// `playSfx()` (:104-113): one SFXAction (its key from the unseeded `MathUtils.random(1)`).
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

/// The monsters of the room that are neither dying nor escaping (:127-133, :143-149; an
/// enhanced-for that only counts).
fn alive_count(g: &Game) -> i32 {
    g.mons
        .list
        .iter()
        .filter(|m| !m.c.is_dying && !m.c.is_escaping)
        .count() as i32
}

/// `setMove(2, DEFEND)` when another monster lives, else `setMove(3, ATTACK, damage.get(1).base,
/// furyHits, true)`.
fn protect_or_fury(g: &mut Game, m: MonRef, protect_leaf: usize, fury_leaf: usize) {
    if alive_count(g) > 1 {
        cov_leaf!(g, ID, protect_leaf);
        abstract_monster::set_move_named(g, m, PROTECT, Intent::Defend);
    } else {
        cov_leaf!(g, ID, fury_leaf);
        let base = g.mons.get(m).damage[1].base;
        let hits = Centurion::f(g, m).fury_hits;
        abstract_monster::set_move(g, m, FURY, Intent::Attack, base, hits, true);
    }
}

impl MonsterClass for Centurion {
    /// Everything the class creates (DamageAction, GainBlockRandomMonsterAction,
    /// ChangeStateAction, SFXAction, RollMoveAction, the Wait placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("SLASH", SLASH), ("PROTECT", PROTECT), ("FURY", FURY)];

    /// The A0 `getMove` leaves, in source order (:125-157).
    const AI_LEAVES: &'static [&'static str] = &[
        "ge65_protect",
        "ge65_fury_alone",
        "slash",
        "protect_after_two_slashes",
        "fury_after_two_slashes_alone",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing inside, writes no field and reads the history and the room's
    /// monsters (how many are neither dying nor escaping: PROTECT with company, FURY alone).
    /// `takeTurn` changes nothing of that before its roll: the default `script_after`. The move
    /// after the current one is a forecast in one respect: the count is read as it stands, and
    /// the player can kill the other monster before the roll.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:78-102). SLASH: `playSfx`, the "MACE_HIT" state, a Wait and a DamageAction
    /// with `damage.get(0)`. PROTECT: a Wait and `GainBlockRandomMonsterAction(this,
    /// blockAmount)`. FURY: `furyHits` times `playSfx`, the state, a Wait and a DamageAction with
    /// `damage.get(1)`. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let mace_hit = |g: &mut Game, idx: usize| {
            play_sfx(g);
            add_to_bottom(
                g,
                Action::ChangeState(ChangeStateAction::new(m, "MACE_HIT")),
            );
            // WaitAction(0.3F): FAST_MODE clamps it
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
            let a = DamageAction::new(
                g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx },
            );
            add_to_bottom(g, Action::Damage(a));
        };
        match g.mons.get(m).next_move {
            SLASH => mace_hit(g, 0),
            PROTECT => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let amount = Self::f(g, m).block_amount;
                let a = GainBlockRandomMonsterAction::new(me, amount);
                add_to_bottom(g, Action::GainBlockRandomMonster(a));
            }
            FURY => {
                // :92 the bound is the field, read once per iteration; nothing in the body
                // changes it.
                let mut i = 0;
                while i < Self::f(g, m).fury_hits {
                    mace_hit(g, 1);
                    i += 1;
                }
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(key)` (:116-122): "MACE_HIT" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `getMove(num)` (:125-157). From 65, unless Protect or Fury was used twice in a row:
    /// Protect while another monster lives, else Fury. Otherwise a Slash, but not three in a row
    /// (then Protect or Fury the same way).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if num >= 65
            && !abstract_monster::last_two_moves(g, m, PROTECT)
            && !abstract_monster::last_two_moves(g, m, FURY)
        {
            protect_or_fury(g, m, LEAF_GE65_PROTECT, LEAF_GE65_FURY_ALONE);
        } else if !abstract_monster::last_two_moves(g, m, SLASH) {
            cov_leaf!(g, ID, LEAF_SLASH);
            let base = g.mons.get(m).damage[0].base;
            abstract_monster::set_move_dmg(g, m, SLASH, Intent::Attack, base);
        } else {
            protect_or_fury(
                g,
                m,
                LEAF_PROTECT_AFTER_TWO_SLASHES,
                LEAF_FURY_AFTER_TWO_SLASHES_ALONE,
            );
        }
    }

    /// `damage(info)` (:160-167): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `die()` (:170-174): the time scale and the shake animation (cosmetic), then
    /// `super.die()`.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Centurion and Healer combat at its first decision.
    fn pair(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::CenturionAndHealer);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// Java-cited (J:monsters/city/Centurion.java:44-75): the A0/A2/A7/A17 values.
    #[test]
    fn constructor_by_ascension() {
        for (asc, hp, dmg, block) in [
            (0, 76..=80, (12, 6), 15),
            (2, 76..=80, (14, 7), 15),
            (7, 78..=83, (14, 7), 15),
            (17, 78..=83, (14, 7), 20),
        ] {
            let (g, r) = pair(asc);
            let mo = g.mons.get(r);
            assert_eq!(mo.id, ID);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!((mo.damage[0].base, mo.damage[1].base), dmg, "A{asc}");
            let f = Centurion::f(&g, r);
            assert_eq!((f.block_amount, f.fury_hits), (block, 3), "A{asc}");
        }
    }

    /// :125-157: from 65 Protect while the Healer lives, Fury alone; Slash below, but not three
    /// in a row.
    #[test]
    fn get_move_leaves() {
        let (mut g, m) = pair(0);
        g.mons.get_mut(m).move_history.clear();
        Centurion::get_move(&mut g, m, 70);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, PROTECT);
        Centurion::get_move(&mut g, m, 0);
        Centurion::get_move(&mut g, m, 0);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, SLASH);
        Centurion::get_move(&mut g, m, 0);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, PROTECT);
        g.mons.list[1].c.is_dying = true;
        Centurion::get_move(&mut g, m, 70);
        let mv = g.mons.get(m).move_.unwrap();
        assert_eq!(
            (mv.next_move, mv.multiplier, mv.is_multi_damage),
            (FURY, 3, true)
        );
    }
}
