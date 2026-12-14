//! Java: com/megacrit/cardcrawl/monsters/beyond/SpireGrowth.java (`Serpent`, M5, "Spire Growth").
//!
//! The A2 damage, the A7 HP and the A17 Constrict (the stronger amount and the CONSTRICT-first
//! rule) are ported literally and verified by lockstep at A0 and A20 (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::{MonsterId, PowerId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::constricted_power;

/// `SpireGrowth`.
pub struct SpireGrowth;

/// The generated id the class registers under (`MonsterId::Serpent`).
pub const ID: MonsterId = MonsterId::Serpent;

crate::java_fields! {
    /// J:monsters/beyond/SpireGrowth.java:28-34
    pub struct Fields {
        tackle_dmg: i32 = "tackleDmg",
        smash_dmg: i32 = "smashDmg",
        constrict_dmg: i32 = "constrictDmg",
        a_2_tackle_dmg: i32 = "A_2_tackleDmg",
        a_2_smash_dmg: i32 = "A_2_smashDmg",
        tackle_dmg_actual: i32 = "tackleDmgActual",
        smash_dmg_actual: i32 = "smashDmgActual",
    }
}

/// `QUICK_TACKLE` (:35).
pub const QUICK_TACKLE: i8 = 1;
/// `CONSTRICT` (:36).
pub const CONSTRICT: i8 = 2;
/// `SMASH` (:37).
pub const SMASH: i8 = 3;

const LEAF_TACKLE: usize = 0;
const LEAF_CONSTRICT: usize = 1;
const LEAF_SMASH: usize = 2;
const LEAF_TACKLE_AFTER_TWO_SMASHES: usize = 3;

/// `new SpireGrowth()` (:39-63); the monster joins the current group at offset `(0, 10)`. The
/// field initialisers (:28-32) run after `super(…)`; `setHp(170)` (190 from A7) is `setHp(hp,
/// hp)`, one `monsterHpRng` draw.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Serpent(Fields {
        tackle_dmg: 16,
        smash_dmg: 22,
        constrict_dmg: 10,
        a_2_tackle_dmg: 18,
        a_2_smash_dmg: 25,
        tackle_dmg_actual: 0,
        smash_dmg_actual: 0,
    });
    g.mons.push_new(r, ID, 170, 0.0, ai);
    // loadAnimation: cosmetic
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 190, 190);
    } else {
        abstract_monster::set_hp(g, r, 170, 170);
    }
    let a2 = g.ascension_level >= 2;
    let f = SpireGrowth::f_mut(g, r);
    if a2 {
        f.tackle_dmg_actual = f.a_2_tackle_dmg;
        f.smash_dmg_actual = f.a_2_smash_dmg;
    } else {
        f.tackle_dmg_actual = f.tackle_dmg;
        f.smash_dmg_actual = f.smash_dmg;
    }
    let (tackle, smash) = (f.tackle_dmg_actual, f.smash_dmg_actual);
    // MathUtils.random() animation time, time scale, stateData mixes: cosmetic
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), tackle));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), smash));
    r
}

impl MonsterClass for SpireGrowth {
    /// Everything the class creates (ConstrictedPower, ApplyPowerAction, ChangeStateAction,
    /// DamageAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("QUICK_TACKLE", QUICK_TACKLE),
        ("CONSTRICT", CONSTRICT),
        ("SMASH", SMASH),
    ];

    /// The A0 `getMove` leaves, in source order (:94-106; the A17 CONSTRICT at :95-96 is not an
    /// A0 leaf).
    const AI_LEAVES: &'static [&'static str] =
        &["tackle", "constrict", "smash", "tackle_after_two_smashes"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing and reads `lastMove`/`lastTwoMoves` and whether the player holds
    /// Constricted (on screen). `takeTurn` changes no field it reads and always queues the roll.
    /// Its CONSTRICT gives the player Constricted before that roll (unless Artifact stops it),
    /// which the roll right after cannot see: both CONSTRICT branches also need
    /// `!lastMove(CONSTRICT)`, false there either way. So the default `script_after` is exact
    /// after every move; `P(next)` reads the player's Constricted as it stands.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:66-91). QUICK_TACKLE: the fast-attack animation and a DamageAction with
    /// `damage.get(0)`. CONSTRICT: the slow-attack animation and Constricted on the player with
    /// this as its source, `constrictDmg` (+2 from A17), through the three-argument
    /// ApplyPowerAction. SMASH: `ChangeStateAction(this, "ATTACK")`, `WaitAction(0.4F)`, a
    /// DamageAction with `damage.get(1)`. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            QUICK_TACKLE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            CONSTRICT => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let dmg = Self::f(g, m).constrict_dmg;
                let amt = if g.ascension_level >= 17 {
                    dmg + 2
                } else {
                    dmg
                };
                let p = constricted_power::new(Creature::Player, me, amt);
                let amount = p.amount;
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, amount);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            SMASH => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:94-106). From A17: CONSTRICT first whenever the player is not
    /// Constricted and it did not just constrict. Then: QUICK_TACKLE below 50 unless its last two
    /// were tackles; CONSTRICT if the player is not Constricted and it did not just constrict;
    /// SMASH unless its last two were smashes; else QUICK_TACKLE.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let tackle = g.mons.get(m).damage[0].base;
        let smash = g.mons.get(m).damage[1].base;
        let constricted = has_power(g, Creature::Player, PowerId::Constricted);
        if g.ascension_level >= 17 && !constricted && !abstract_monster::last_move(g, m, CONSTRICT)
        {
            abstract_monster::set_move_named(g, m, CONSTRICT, Intent::StrongDebuff);
        } else if num < 50 && !abstract_monster::last_two_moves(g, m, QUICK_TACKLE) {
            cov_leaf!(g, ID, LEAF_TACKLE);
            abstract_monster::set_move_dmg(g, m, QUICK_TACKLE, Intent::Attack, tackle);
        } else if !constricted && !abstract_monster::last_move(g, m, CONSTRICT) {
            cov_leaf!(g, ID, LEAF_CONSTRICT);
            abstract_monster::set_move_named(g, m, CONSTRICT, Intent::StrongDebuff);
        } else if !abstract_monster::last_two_moves(g, m, SMASH) {
            cov_leaf!(g, ID, LEAF_SMASH);
            abstract_monster::set_move_dmg(g, m, SMASH, Intent::Attack, smash);
        } else {
            cov_leaf!(g, ID, LEAF_TACKLE_AFTER_TWO_SMASHES);
            abstract_monster::set_move_dmg(g, m, QUICK_TACKLE, Intent::Attack, tackle);
        }
    }

    // Overrides with no logic to port:
    //   damage (:109-116): the base body, then the Hurt animation
    //   changeState (:119-126): ATTACK sets animations only
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:monsters/beyond/SpireGrowth.java:39-63; MonsterHelper.java:465-466): one
    /// `monsterHpRng` draw (`setHp(hp)`), 170 HP (190 from A7), the A2 damage.
    #[test]
    fn encounter_and_constructor() {
        for (asc, hp, tackle, smash) in [(0, 170, 16, 22), (2, 170, 18, 25), (7, 190, 18, 25)] {
            let mut spec = CombatSpec::ironclad_starter(3, EncounterId::SpireGrowth);
            spec.ascension = asc;
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            let r = g.mons.list[0].r;
            assert_eq!(g.mons.list.len(), 1);
            let mo = g.mons.get(r);
            assert_eq!((mo.id, mo.c.max_hp, mo.c.hp), (ID, hp, hp), "A{asc}");
            assert_eq!((mo.damage[0].base, mo.damage[1].base), (tackle, smash));
            let before = g.rng.monster_hp.counter;
            new(&mut g);
            assert_eq!(g.rng.monster_hp.counter, before + 1);
        }
    }
}
