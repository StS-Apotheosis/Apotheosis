//! Java: com/megacrit/cardcrawl/monsters/city/Chosen.java (M5 track MC).
//!
//! The A2 damage, A7 HP and A17 move rule (Hex first, no opening Poke) are ported literally and
//! verified by lockstep at A0 and A20 (the spec's `ascension`). Hex is `powers::hex_power`.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{hex_power, strength_power, vulnerable_power, weak_power};

/// `Chosen`.
pub struct Chosen;

/// The generated id the class registers under (`MonsterId::Chosen`).
pub const ID: MonsterId = MonsterId::Chosen;

crate::java_fields! {
    /// J:monsters/city/Chosen.java:46-59
    pub struct Fields {
        zap_dmg: i32 = "zapDmg",
        debilitate_dmg: i32 = "debilitateDmg",
        poke_dmg: i32 = "pokeDmg",
        first_turn: bool = "firstTurn",
        used_hex: bool = "usedHex",
    }
}

/// `ZAP` (:52).
pub const ZAP: i8 = 1;
/// `DRAIN` (:53).
pub const DRAIN: i8 = 2;
/// `DEBILITATE` (:54).
pub const DEBILITATE: i8 = 3;
/// `HEX` (:55).
pub const HEX: i8 = 4;
/// `POKE` (:56).
pub const POKE: i8 = 5;

/// The `damage` list's order (:85-87): zap, debilitate, poke.
const ZAP_IDX: usize = 0;
const DEBILITATE_IDX: usize = 1;
const POKE_IDX: usize = 2;

const LEAF_FIRST_TURN_POKE: usize = 0;
const LEAF_HEX: usize = 1;
const LEAF_LT50_DEBILITATE: usize = 2;
const LEAF_GE50_DRAIN: usize = 3;
const LEAF_LT40_ZAP: usize = 4;
const LEAF_GE40_POKE: usize = 5;

/// `new Chosen()` (:61-63): `this(0.0F, 0.0F)`.
pub fn new(g: &mut Game) -> MonRef {
    new_2(g, 0.0, 0.0)
}

/// `new Chosen(x, y)` (:65-94); the monster joins the current group. `super(…, 99, …, x, -20.0F
/// + y)`; one `monsterHpRng` draw (`setHp`).
pub fn new_2(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:58-59) run after `super(...)`, before the body: `firstTurn` true,
    // `usedHex` false; the damage fields have none.
    let ai = MonsterAi::Chosen(Fields {
        zap_dmg: 0,
        debilitate_dmg: 0,
        poke_dmg: 0,
        first_turn: true,
        used_hex: false,
    });
    g.mons.push_new(r, ID, 99, x, ai);
    // dialogX/Y: text position
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 98, 103);
    } else {
        abstract_monster::set_hp(g, r, 95, 99);
    }
    let (zap_dmg, debilitate_dmg, poke_dmg) = if g.ascension_level >= 2 {
        (21, 12, 6)
    } else {
        (18, 10, 5)
    };
    let f = Chosen::f_mut(g, r);
    f.zap_dmg = zap_dmg;
    f.debilitate_dmg = debilitate_dmg;
    f.poke_dmg = poke_dmg;
    let mo = g.mons.get_mut(r);
    for d in [zap_dmg, debilitate_dmg, poke_dmg] {
        mo.damage
            .push(DamageInfo::normal(Some(Creature::Monster(r)), d));
    }
    // loadAnimation, the Idle track's MathUtils.random() time, the mixes and time scale: cosmetic
    r
}

/// `setMove(3, ATTACK_DEBUFF, damage.get(1).base)` below 50, else `setMove(2, DEBUFF)`.
fn set_debilitate_or_drain(g: &mut Game, m: MonRef, num: i32) {
    if num < 50 {
        cov_a0_leaf(g, LEAF_LT50_DEBILITATE);
        let base = g.mons.get(m).damage[DEBILITATE_IDX].base;
        abstract_monster::set_move_dmg(g, m, DEBILITATE, Intent::AttackDebuff, base);
    } else {
        cov_a0_leaf(g, LEAF_GE50_DRAIN);
        abstract_monster::set_move_named(g, m, DRAIN, Intent::Debuff);
    }
}

/// `setMove(1, ATTACK, damage.get(0).base)` below 40, else `setMove(5, ATTACK,
/// damage.get(2).base, 2, true)`.
fn set_zap_or_poke(g: &mut Game, m: MonRef, num: i32) {
    if num < 40 {
        cov_a0_leaf(g, LEAF_LT40_ZAP);
        let base = g.mons.get(m).damage[ZAP_IDX].base;
        abstract_monster::set_move_dmg(g, m, ZAP, Intent::Attack, base);
    } else {
        cov_a0_leaf(g, LEAF_GE40_POKE);
        set_poke(g, m);
    }
}

/// `setMove(5, ATTACK, damage.get(2).base, 2, true)`.
fn set_poke(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[POKE_IDX].base;
    abstract_monster::set_move(g, m, POKE, Intent::Attack, base, 2, true);
}

/// The leaves the A0 and A17 branches share (:146-155 and :163-172) count as A0 leaves only
/// below A17.
fn cov_a0_leaf(g: &mut Game, leaf: usize) {
    if g.ascension_level < 17 {
        cov_leaf!(g, ID, leaf);
    }
}

impl MonsterClass for Chosen {
    /// Everything the class creates (HexPower and its Dazed, WeakPower, StrengthPower,
    /// VulnerablePower, ApplyPowerAction, DamageAction, ChangeStateAction, RollMoveAction, the
    /// Talk, Wait, FastShake and slow-attack placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("ZAP", ZAP),
        ("DRAIN", DRAIN),
        ("DEBILITATE", DEBILITATE),
        ("HEX", HEX),
        ("POKE", POKE),
    ];

    /// The A0 `getMove` leaves, in source order (:157-173; the A17 branch at :142-156 is not an
    /// A0 leaf).
    const AI_LEAVES: &'static [&'static str] = &[
        "first_turn_poke",
        "hex",
        "lt50_debilitate",
        "ge50_drain",
        "lt40_zap",
        "ge40_poke",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing inside and reads the history, `firstTurn` (below A17) and
    /// `usedHex`, which only it writes, each on a roll that is certain (the opening POKE, the
    /// HEX). `takeTurn` changes no field it reads and always queues the roll: the default
    /// `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:97-129). ZAP: a FastShake and a DamageAction with `damage.get(0)`. DRAIN:
    /// Weak 3 on the player, Strength 3 for itself. DEBILITATE: the slow attack, a DamageAction
    /// with `damage.get(1)` and Vulnerable 2. HEX: a TalkAction, the "ATTACK" state, a Wait and
    /// Hex 1 on the player (the three-argument form: stack amount 1). POKE: the slow attack and
    /// two DamageActions with `damage.get(2)`. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let hit = |g: &mut Game, idx: usize| {
            let a = DamageAction::new(
                g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx },
            );
            add_to_bottom(g, Action::Damage(a));
        };
        match g.mons.get(m).next_move {
            ZAP => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::FastShake));
                hit(g, ZAP_IDX);
            }
            DRAIN => {
                let p = weak_power::new(Creature::Player, 3, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 3);
                add_to_bottom(g, Action::ApplyPower(a));
                let p = strength_power::new(me, 3);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, 3);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            DEBILITATE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                hit(g, DEBILITATE_IDX);
                let p = vulnerable_power::new(g, Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            HEX => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                // WaitAction(0.2F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let p = hex_power::new(Creature::Player, 1);
                let stack = p.amount;
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, stack);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            POKE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                hit(g, POKE_IDX);
                hit(g, POKE_IDX);
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(key)` (:132-138): "ATTACK" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `getMove(num)` (:141-174). A0: Poke on the first turn, Hex on the second; then Debilitate
    /// (below 50) or Drain unless one of them was the last move, else Zap (below 40) or Poke.
    /// A17: no opening Poke (`firstTurn` is never read), Hex first.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if g.ascension_level >= 17 {
            if !Self::f(g, m).used_hex {
                Self::f_mut(g, m).used_hex = true;
                abstract_monster::set_move_named(g, m, HEX, Intent::StrongDebuff);
            } else if !abstract_monster::last_move(g, m, DEBILITATE)
                && !abstract_monster::last_move(g, m, DRAIN)
            {
                set_debilitate_or_drain(g, m, num);
            } else {
                set_zap_or_poke(g, m, num);
            }
        } else if Self::f(g, m).first_turn {
            Self::f_mut(g, m).first_turn = false;
            cov_leaf!(g, ID, LEAF_FIRST_TURN_POKE);
            set_poke(g, m);
        } else if !Self::f(g, m).used_hex {
            Self::f_mut(g, m).used_hex = true;
            cov_leaf!(g, ID, LEAF_HEX);
            abstract_monster::set_move_named(g, m, HEX, Intent::StrongDebuff);
        } else if !abstract_monster::last_move(g, m, DEBILITATE)
            && !abstract_monster::last_move(g, m, DRAIN)
        {
            set_debilitate_or_drain(g, m, num);
        } else {
            set_zap_or_poke(g, m, num);
        }
    }

    /// `damage(info)` (:177-184): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `die()` (:187-190): `super.die()`, then the death sound (cosmetic).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature::has_power;
    use crate::generated::ids::{CardId, EncounterId, PowerId};
    use crate::input::{Input, apply_input};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Chosen combat at its first decision.
    fn chosen(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::Chosen);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// Java-cited (J:monsters/city/Chosen.java:65-94, :141-174): the A0/A2/A7 values in the
    /// `damage` order (zap, debilitate, poke); A0 opens with Poke, A17 with Hex.
    #[test]
    fn constructor_by_ascension() {
        for (asc, hp, dmg, first) in [
            (0, 95..=99, (18, 10, 5), POKE),
            (2, 95..=99, (21, 12, 6), POKE),
            (7, 98..=103, (21, 12, 6), POKE),
            (17, 98..=103, (21, 12, 6), HEX),
        ] {
            let (g, r) = chosen(asc);
            let mo = g.mons.get(r);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            let d = &mo.damage;
            assert_eq!((d[0].base, d[1].base, d[2].base), dmg, "A{asc}");
            assert_eq!(mo.next_move, first, "A{asc}");
        }
    }

    /// :157-173: Poke, Hex, then Debilitate/Drain and Zap/Poke in turn.
    #[test]
    fn get_move_sequence() {
        let (mut g, m) = chosen(0);
        Chosen::get_move(&mut g, m, 0);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, HEX);
        Chosen::get_move(&mut g, m, 49);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, DEBILITATE);
        Chosen::get_move(&mut g, m, 39);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, ZAP);
        Chosen::get_move(&mut g, m, 50);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, DRAIN);
        Chosen::get_move(&mut g, m, 40);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, POKE);
    }

    /// J:powers/HexPower.java:28-33: with Hex on the player, a Defend (a skill) queues one Dazed
    /// into the draw pile; a Strike does not.
    #[test]
    fn hex_shuffles_dazed_on_non_attacks() {
        let (mut g, _) = chosen(0);
        let p = hex_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(&mut g, Some(Creature::Player), None, p, 1);
        add_to_bottom(&mut g, Action::ApplyPower(a));
        run_until_decision(&mut g);
        assert!(has_power(&g, Creature::Player, PowerId::Hex));
        let dazed = |g: &Game| {
            let pile = &g.player.draw;
            pile.iter()
                .filter(|&&c| g.cards[c].id == CardId::Dazed)
                .count()
        };
        let in_hand =
            |g: &Game, id: CardId| g.player.hand.iter().position(|&c| g.cards[c].id == id);
        let before = dazed(&g);
        let strike = in_hand(&g, CardId::StrikeR).expect("a Strike in the opening hand");
        apply_input(
            &mut g,
            Input::Play {
                hand: strike,
                target: Some(0),
            },
        )
        .unwrap();
        run_until_decision(&mut g);
        assert_eq!(dazed(&g), before);
        if let Some(defend) = in_hand(&g, CardId::DefendR) {
            apply_input(
                &mut g,
                Input::Play {
                    hand: defend,
                    target: None,
                },
            )
            .unwrap();
            run_until_decision(&mut g);
            assert_eq!(dazed(&g), before + 1);
        }
    }
}
