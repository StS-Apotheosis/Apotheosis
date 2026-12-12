//! Java: com/megacrit/cardcrawl/monsters/beyond/WrithingMass.java (M5, "Writhing Mass").
//!
//! The A2 damage and the A7 HP are ported literally and verified by lockstep at A0 and A20 (the
//! spec's `ascension`). Reactive (`powers::reactive_power`) re-rolls its intent when a hit leaves
//! it alive; Malleable (`powers::malleable_power`, track MC) blocks each hit. Implant
//! (MEGA_DEBUFF) adds a Parasite to the master deck through `AddCardToDeckAction`.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::add_card_to_deck_action::AddCardToDeckAction;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{malleable_power, reactive_power, vulnerable_power, weak_power};
use crate::{cov_leaf, rng, site};

/// `WrithingMass`.
pub struct WrithingMass;

/// The generated id the class registers under (`MonsterId::WrithingMass`).
pub const ID: MonsterId = MonsterId::WrithingMass;

crate::java_fields! {
    /// J:monsters/beyond/WrithingMass.java:33-36
    pub struct Fields {
        first_move: bool = "firstMove",
        used_mega_debuff: bool = "usedMegaDebuff",
        normal_debuff_amt: i32 = "normalDebuffAmt",
    }
}

/// `BIG_HIT` (:37).
pub const BIG_HIT: i8 = 0;
/// `MULTI_HIT` (:38).
pub const MULTI_HIT: i8 = 1;
/// `ATTACK_BLOCK` (:39).
pub const ATTACK_BLOCK: i8 = 2;
/// `ATTACK_DEBUFF` (:40).
pub const ATTACK_DEBUFF: i8 = 3;
/// `MEGA_DEBUFF` (:41).
pub const MEGA_DEBUFF: i8 = 4;

/// `HIT_COUNT` (:35): MULTI_HIT's hits.
const HIT_COUNT: i32 = 3;

const LEAF_FIRST_MULTI_HIT: usize = 0;
const LEAF_FIRST_ATTACK_BLOCK: usize = 1;
const LEAF_FIRST_ATTACK_DEBUFF: usize = 2;
const LEAF_BIG_HIT: usize = 3;
const LEAF_BIG_HIT_REROLL: usize = 4;
const LEAF_MEGA_DEBUFF: usize = 5;
const LEAF_BIG_HIT_AFTER_MEGA: usize = 6;
const LEAF_MEGA_REROLL: usize = 7;
const LEAF_ATTACK_DEBUFF: usize = 8;
const LEAF_ATTACK_DEBUFF_REROLL_LOW: usize = 9;
const LEAF_ATTACK_DEBUFF_REROLL_HIGH: usize = 10;
const LEAF_MULTI_HIT: usize = 11;
const LEAF_ATTACK_BLOCK_AFTER_MULTI: usize = 12;
const LEAF_MULTI_HIT_REROLL: usize = 13;
const LEAF_ATTACK_BLOCK: usize = 14;
const LEAF_ATTACK_BLOCK_REROLL: usize = 15;

/// `new WrithingMass()` (:43-68); the monster joins the current group at offset `(0, 15)`. The
/// initialisers `firstMove = true`, `usedMegaDebuff = false` run after `super(…)`; `setHp(160)`
/// (175 from A7) is `setHp(hp, hp)`, one `monsterHpRng` draw. Four damage infos: BIG_HIT,
/// MULTI_HIT, ATTACK_BLOCK, ATTACK_DEBUFF.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::WrithingMass(Fields {
        first_move: true,
        used_mega_debuff: false,
        normal_debuff_amt: 0,
    });
    g.mons.push_new(r, ID, 160, 0.0, ai);
    // loadAnimation, MathUtils.random() animation time, stateData mix: cosmetic
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 175, 175);
    } else {
        abstract_monster::set_hp(g, r, 160, 160);
    }
    let dmg: [i32; 4] = if g.ascension_level >= 2 {
        [38, 9, 16, 12]
    } else {
        [32, 7, 15, 10]
    };
    let mo = g.mons.get_mut(r);
    for d in dmg {
        mo.damage
            .push(DamageInfo::normal(Some(Creature::Monster(r)), d));
    }
    WrithingMass::f_mut(g, r).normal_debuff_amt = 2;
    r
}

/// `setMove(1, ATTACK, damage.get(1).base, 3, true)`.
fn set_multi_hit(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[1].base;
    abstract_monster::set_move(g, m, MULTI_HIT, Intent::Attack, base, HIT_COUNT, true);
}

/// `setMove(k, intent, damage.get(k).base)` for BIG_HIT, ATTACK_BLOCK and ATTACK_DEBUFF (each
/// move's damage info has its byte's index).
fn set_single(g: &mut Game, m: MonRef, mv: i8, intent: Intent) {
    let base = g.mons.get(m).damage[mv as usize].base;
    abstract_monster::set_move_dmg(g, m, mv, intent, base);
}

impl MonsterClass for WrithingMass {
    /// Everything the class creates (ReactivePower, MalleablePower, WeakPower, VulnerablePower,
    /// the Parasite through AddCardToDeckAction, ApplyPowerAction, ChangeStateAction,
    /// DamageAction, GainBlockAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("BIG_HIT", BIG_HIT),
        ("MULTI_HIT", MULTI_HIT),
        ("ATTACK_BLOCK", ATTACK_BLOCK),
        ("ATTACK_DEBUFF", ATTACK_DEBUFF),
        ("MEGA_DEBUFF", MEGA_DEBUFF),
    ];

    /// The A0 `getMove` leaves, in source order (:143-192); the rerolls recurse into `getMove`
    /// with a fresh `aiRng` draw.
    const AI_LEAVES: &'static [&'static str] = &[
        "first_multi_hit",
        "first_attack_block",
        "first_attack_debuff",
        "big_hit",
        "big_hit_reroll",
        "mega_debuff",
        "big_hit_after_mega",
        "mega_reroll",
        "attack_debuff",
        "attack_debuff_reroll_low",
        "attack_debuff_reroll_high",
        "multi_hit",
        "attack_block_after_multi",
        "multi_hit_reroll",
        "attack_block",
        "attack_block_reroll",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws, rerolls (the helpers) and reads `firstMove`, `usedMegaDebuff` and
    /// `lastMove`. `takeTurn` always queues the roll, and its MEGA_DEBUFF sets `usedMegaDebuff`:
    /// [`WrithingMass::script_after`]. Reactive rolls again when it is hit (a roll like any
    /// other: under Runic Dome the belief becomes the mixture over the move it replaces).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): MEGA_DEBUFF sets `usedMegaDebuff` (:115); every move is
    /// followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == MEGA_DEBUFF {
            Self::f_mut(g, m).used_mega_debuff = true;
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:71-74): Reactive, then Malleable (3), each through the
    /// three-argument ApplyPowerAction.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = reactive_power::new(me);
        let amount = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
        add_to_bottom(g, Action::ApplyPower(a));
        let p = malleable_power::new(me);
        let amount = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:77-121). BIG_HIT: `ChangeStateAction(this, "ATTACK")`, `WaitAction(0.4F)`,
    /// a DamageAction with `damage.get(0)`. MULTI_HIT: the slow-attack animation, three
    /// DamageActions with `damage.get(1)`. ATTACK_BLOCK: the fast-attack animation, a
    /// DamageAction with `damage.get(2)`, then block `damage.get(2).base` (read now).
    /// ATTACK_DEBUFF: a DamageAction with `damage.get(3)`, Weak then Vulnerable
    /// `normalDebuffAmt` on the player (monster-sourced), then the fast-attack animation.
    /// MEGA_DEBUFF: `usedMegaDebuff = true` here, a FastShakeAction (display, a queue slot), then
    /// `AddCardToDeckAction(CardLibrary.getCard("Parasite").makeCopy())`. Then the
    /// RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let mv = g.mons.get(m).next_move;
        match mv {
            BIG_HIT => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            MULTI_HIT => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                for _ in 0..HIT_COUNT {
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 1 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            ATTACK_BLOCK => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 2 },
                );
                add_to_bottom(g, Action::Damage(a));
                let block = g.mons.get(m).damage[2].base;
                let a = GainBlockAction::new(Some(me), Some(me), block);
                add_to_bottom(g, Action::GainBlock(a));
            }
            ATTACK_DEBUFF => {
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 3 },
                );
                add_to_bottom(g, Action::Damage(a));
                let amt = Self::f(g, m).normal_debuff_amt;
                let w = weak_power::new(Creature::Player, amt, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), w, amt);
                add_to_bottom(g, Action::ApplyPower(a));
                let v = vulnerable_power::new(g, Creature::Player, amt, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), v, amt);
                add_to_bottom(g, Action::ApplyPower(a));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
            }
            MEGA_DEBUFF => {
                Self::f_mut(g, m).used_mega_debuff = true;
                add_to_bottom(g, Action::cosmetic(CosmeticClass::FastShake));
                let parasite = abstract_card::make_copy(CardId::Parasite, &mut g.ids);
                let c = g.cards.push(parasite);
                add_to_bottom(g, Action::AddCardToDeck(AddCardToDeckAction::new(c)));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:143-192). The first move: MULTI_HIT below 33, ATTACK_BLOCK below 66, else
    /// ATTACK_DEBUFF; `firstMove` cleared. Later, by `num`: below 10 BIG_HIT unless it just did
    /// (else again with `aiRng.random(10, 99)`); below 20 MEGA_DEBUFF once (not twice running),
    /// else BIG_HIT on `aiRng.randomBoolean(0.1F)`, else again with `random(20, 99)`; below 40
    /// ATTACK_DEBUFF unless it just did, else again with `random(19)` on `randomBoolean(0.4F)` or
    /// `random(40, 99)`; below 70 MULTI_HIT unless it just did, else ATTACK_BLOCK on
    /// `randomBoolean(0.3F)` or again with `random(39)`; else ATTACK_BLOCK unless it just did,
    /// else again with `random(69)`. A later move ends with `createIntent()`, after any
    /// recursion (so a reroll creates the intent twice).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if Self::f(g, m).first_move {
            Self::f_mut(g, m).first_move = false;
            if num < 33 {
                cov_leaf!(g, ID, LEAF_FIRST_MULTI_HIT);
                set_multi_hit(g, m);
            } else if num < 66 {
                cov_leaf!(g, ID, LEAF_FIRST_ATTACK_BLOCK);
                set_single(g, m, ATTACK_BLOCK, Intent::AttackDefend);
            } else {
                cov_leaf!(g, ID, LEAF_FIRST_ATTACK_DEBUFF);
                set_single(g, m, ATTACK_DEBUFF, Intent::AttackDebuff);
            }
            return;
        }
        let site = site!("WrithingMass#getMove");
        if num < 10 {
            if !abstract_monster::last_move(g, m, BIG_HIT) {
                cov_leaf!(g, ID, LEAF_BIG_HIT);
                set_single(g, m, BIG_HIT, Intent::Attack);
            } else {
                cov_leaf!(g, ID, LEAF_BIG_HIT_REROLL);
                abstract_monster::get_move_random_range(g, m, 10, 99, site);
            }
        } else if num < 20 {
            if !Self::f(g, m).used_mega_debuff && !abstract_monster::last_move(g, m, MEGA_DEBUFF) {
                cov_leaf!(g, ID, LEAF_MEGA_DEBUFF);
                abstract_monster::set_move_named(g, m, MEGA_DEBUFF, Intent::StrongDebuff);
            } else if rng!(g, AiRng.random_boolean_chance(0.1), site) {
                cov_leaf!(g, ID, LEAF_BIG_HIT_AFTER_MEGA);
                set_single(g, m, BIG_HIT, Intent::Attack);
            } else {
                cov_leaf!(g, ID, LEAF_MEGA_REROLL);
                abstract_monster::get_move_random_range(g, m, 20, 99, site);
            }
        } else if num < 40 {
            if !abstract_monster::last_move(g, m, ATTACK_DEBUFF) {
                cov_leaf!(g, ID, LEAF_ATTACK_DEBUFF);
                set_single(g, m, ATTACK_DEBUFF, Intent::AttackDebuff);
            } else if rng!(g, AiRng.random_boolean_chance(0.4), site) {
                cov_leaf!(g, ID, LEAF_ATTACK_DEBUFF_REROLL_LOW);
                abstract_monster::get_move_random(g, m, 19, site);
            } else {
                cov_leaf!(g, ID, LEAF_ATTACK_DEBUFF_REROLL_HIGH);
                abstract_monster::get_move_random_range(g, m, 40, 99, site);
            }
        } else if num < 70 {
            if !abstract_monster::last_move(g, m, MULTI_HIT) {
                cov_leaf!(g, ID, LEAF_MULTI_HIT);
                set_multi_hit(g, m);
            } else if rng!(g, AiRng.random_boolean_chance(0.3), site) {
                cov_leaf!(g, ID, LEAF_ATTACK_BLOCK_AFTER_MULTI);
                set_single(g, m, ATTACK_BLOCK, Intent::AttackDefend);
            } else {
                cov_leaf!(g, ID, LEAF_MULTI_HIT_REROLL);
                abstract_monster::get_move_random(g, m, 39, site);
            }
        } else if !abstract_monster::last_move(g, m, ATTACK_BLOCK) {
            cov_leaf!(g, ID, LEAF_ATTACK_BLOCK);
            set_single(g, m, ATTACK_BLOCK, Intent::AttackDefend);
        } else {
            cov_leaf!(g, ID, LEAF_ATTACK_BLOCK_REROLL);
            abstract_monster::get_move_random(g, m, 69, site);
        }
        abstract_monster::create_intent(g, m);
    }

    // Overrides with no logic to port:
    //   damage (:124-131): the Hit animation, then the base body
    //   changeState (:134-140): ATTACK sets animations only
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:monsters/beyond/WrithingMass.java:43-68; MonsterHelper.java:479-480): one
    /// `monsterHpRng` draw (`setHp(hp)`), 160 HP (175 from A7), the A2 damage, `normalDebuffAmt`
    /// 2.
    #[test]
    fn encounter_and_constructor() {
        for (asc, hp, dmg) in [
            (0, 160, [32, 7, 15, 10]),
            (2, 160, [38, 9, 16, 12]),
            (7, 175, [38, 9, 16, 12]),
        ] {
            let mut spec = CombatSpec::ironclad_starter(3, EncounterId::WrithingMass);
            spec.ascension = asc;
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            let r = g.mons.list[0].r;
            let mo = g.mons.get(r);
            assert_eq!((mo.id, mo.c.max_hp, mo.c.hp), (ID, hp, hp), "A{asc}");
            let got: Vec<i32> = mo.damage.iter().map(|d| d.base).collect();
            assert_eq!(got, dmg);
            assert_eq!(WrithingMass::f(&g, r).normal_debuff_amt, 2);
            let before = g.rng.monster_hp.counter;
            new(&mut g);
            assert_eq!(g.rng.monster_hp.counter, before + 1);
        }
    }

    /// :153-191: a later move creates its intent in `getMove` itself (the base `rollMove` does
    /// not), and MEGA_DEBUFF comes at most once.
    #[test]
    fn later_moves_create_their_intent() {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::WrithingMass);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        let r = new(&mut g);
        WrithingMass::get_move(&mut g, r, 50);
        assert_eq!(g.mons.get(r).move_.unwrap().next_move, ATTACK_BLOCK);
        assert_eq!(
            g.mons.get(r).next_move,
            -1,
            "the first move creates no intent"
        );
        WrithingMass::get_move(&mut g, r, 15);
        assert_eq!(g.mons.get(r).next_move, MEGA_DEBUFF);
        assert_eq!(g.mons.get(r).intent, Intent::StrongDebuff);
        WrithingMass::f_mut(&mut g, r).used_mega_debuff = true;
        WrithingMass::get_move(&mut g, r, 50);
        assert_eq!(g.mons.get(r).next_move, MULTI_HIT);
    }
}
