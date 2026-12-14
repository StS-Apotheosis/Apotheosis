//! Java: com/megacrit/cardcrawl/monsters/exordium/Hexaghost.java
//!
//! A0 and the A4/A9/A19 branches are verified by lockstep at every level (the spec's `ascension`,
//! since 2026-10-01).
//!
//! The orb cycle: `init()` sets ACTIVATE; ACTIVATE ("Activate": six orbs lit) sets DIVIDER with
//! `damage[2].base = player.currentHealth / 12 + 1`; DIVIDER's six hits end in "Deactivate" (no
//! orb lit). From then on each move lights one orb ("Activate Orb") and its RollMoveAction picks
//! the next move from `orbActiveCount`: SEAR, TACKLE, SEAR, INFLAME, TACKLE, SEAR, then INFERNO
//! at six (which "Activate Orb" also sets directly), whose "Deactivate" starts the cycle again.
//! The orbs and the body are render objects (`orbs`, `body`: allowlisted undeclared fields); only
//! `orbActiveCount` is logic.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::burn_increase_action::BurnIncreaseAction;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::strength_power;

/// `Hexaghost`.
pub struct Hexaghost;

/// The generated id the class registers under (`MonsterId::Hexaghost`).
pub const ID: MonsterId = MonsterId::Hexaghost;

crate::java_fields! {
    /// J:monsters/exordium/Hexaghost.java:56-78
    pub struct Fields {
        sear_dmg: i32 = "searDmg",
        strengthen_block_amt: i32 = "strengthenBlockAmt",
        str_amount: i32 = "strAmount",
        sear_burn_count: i32 = "searBurnCount",
        fire_tackle_dmg: i32 = "fireTackleDmg",
        fire_tackle_count: i32 = "fireTackleCount",
        inferno_dmg: i32 = "infernoDmg",
        inferno_hits: i32 = "infernoHits",
        activated: bool = "activated",
        burn_upgraded: bool = "burnUpgraded",
        orb_active_count: i32 = "orbActiveCount",
    }
}

// Fields with no canonical type, allowlisted in `UNDECLARED_ALLOWED` (xtask/src/oracle_gate.rs)
// as render objects: `orbs` (ArrayList<HexaghostOrb>: positions, `activated`/`hidden` flags read
// only by rendering) and `body` (HexaghostBody).

/// `DIVIDER` (:64).
pub const DIVIDER: i8 = 1;
/// `TACKLE` (:65).
pub const TACKLE: i8 = 2;
/// `INFLAME` (:66).
pub const INFLAME: i8 = 3;
/// `SEAR` (:67).
pub const SEAR: i8 = 4;
/// `ACTIVATE` (:68).
pub const ACTIVATE: i8 = 5;
/// `INFERNO` (:69).
pub const INFERNO: i8 = 6;

const LEAF_ACTIVATE: usize = 0;
/// `orbActiveCount` 0-6 → leaves 1-7.
const LEAF_ORB0: usize = 1;

/// `new Hexaghost()` (:81-115); the monster joins the current group.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:56-78) run after `super(...)`, before the body;
    // `searDmg`, `strAmount`, `searBurnCount`, `fireTackleDmg` and `infernoDmg` have none.
    let ai = MonsterAi::Hexaghost(Fields {
        sear_dmg: 0,
        strengthen_block_amt: 12,
        str_amount: 0,
        sear_burn_count: 0,
        fire_tackle_dmg: 0,
        fire_tackle_count: 2,
        inferno_dmg: 0,
        inferno_hits: 6,
        activated: false,
        burn_upgraded: false,
        orb_active_count: 0,
    });
    // super(NAME, "Hexaghost", 250, 20.0F, 0.0F, 450.0F, 450.0F, IMAGE): offsetX 0
    g.mons.push_new(r, ID, 250, 0.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Boss;
    // new HexaghostBody(this), disposables, createOrbs() (:123-130): render objects
    // setHp(hp) = setHp(hp, hp): one monsterHpRng draw either way.
    if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 264, 264);
    } else {
        abstract_monster::set_hp(g, r, 250, 250);
    }
    let (str_amount, sear_burn_count, fire_tackle_dmg, inferno_dmg) = if g.ascension_level >= 19 {
        (3, 2, 6, 3)
    } else if g.ascension_level >= 4 {
        (2, 1, 6, 3)
    } else {
        (2, 1, 5, 2)
    };
    let f = Hexaghost::f_mut(g, r);
    f.str_amount = str_amount;
    f.sear_burn_count = sear_burn_count;
    f.fire_tackle_dmg = fire_tackle_dmg;
    f.inferno_dmg = inferno_dmg;
    f.sear_dmg = 6;
    let sear_dmg = f.sear_dmg;
    // damage[0] TACKLE, [1] SEAR, [2] DIVIDER (-1 until ACTIVATE sets it), [3] INFERNO.
    let me = Some(Creature::Monster(r));
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(me, fire_tackle_dmg));
    mo.damage.push(DamageInfo::normal(me, sear_dmg));
    mo.damage.push(DamageInfo::normal(me, -1));
    mo.damage.push(DamageInfo::normal(me, inferno_dmg));
    r
}

/// `setMove(BURN_NAME, 6, ATTACK_DEBUFF, damage[3].base, infernoHits, true)` (:242, :274).
fn set_inferno(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[3].base;
    let hits = Hexaghost::f(g, m).inferno_hits;
    abstract_monster::set_move(g, m, INFERNO, Intent::AttackDebuff, base, hits, true);
}

/// `setMove(SEAR_NAME, 4, ATTACK_DEBUFF, damage[1].base)` (:224, :230, :239).
fn set_sear(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[1].base;
    abstract_monster::set_move_dmg(g, m, SEAR, Intent::AttackDebuff, base);
}

/// `setMove(2, ATTACK, damage[0].base, fireTackleCount, true)` (:227, :236).
fn set_tackle(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[0].base;
    let count = Hexaghost::f(g, m).fire_tackle_count;
    abstract_monster::set_move(g, m, TACKLE, Intent::Attack, base, count, true);
}

fn change_state_action(g: &mut Game, m: MonRef, state_name: &'static str) {
    add_to_bottom(
        g,
        Action::ChangeState(ChangeStateAction::new(m, state_name)),
    );
}

fn damage_player(g: &mut Game, m: MonRef, idx: usize) {
    let a = DamageAction::new(
        g,
        Some(Creature::Player),
        DamageInfoRef::MonsterMove { m, idx },
    );
    add_to_bottom(g, Action::Damage(a));
}

impl MonsterClass for Hexaghost {
    /// Everything the class creates (StrengthPower, Burn through MakeTempCardInDiscardAction and
    /// BurnIncreaseAction, ApplyPowerAction, ChangeStateAction, DamageAction, GainBlockAction,
    /// RollMoveAction, SFXAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("DIVIDER", DIVIDER),
        ("TACKLE", TACKLE),
        ("INFLAME", INFLAME),
        ("SEAR", SEAR),
        ("ACTIVATE", ACTIVATE),
        ("INFERNO", INFERNO),
    ];

    /// The A0 `getMove` leaves, in source order (:217-245): the first call (`init()`), then one
    /// per `orbActiveCount` case (a count outside 0-6 sets nothing; none occurs).
    const AI_LEAVES: &'static [&'static str] = &[
        "first_ACTIVATE",
        "orb0_SEAR",
        "orb1_TACKLE",
        "orb2_SEAR",
        "orb3_INFLAME",
        "orb4_TACKLE",
        "orb5_SEAR",
        "orb6_INFERNO",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` draws nothing and reads
    /// `activated` (set on every path of the first call) and `orbActiveCount`, which the
    /// `ChangeStateAction`s `takeTurn` queues before its roll move; ACTIVATE sets DIVIDER itself
    /// (its damage from the player's HP then): [`Hexaghost::script_after`]. The trigger is public
    /// and deterministic: "Activate Orb" reaching six sets INFERNO at once (the lit orbs are on
    /// screen), and the roll behind it sets INFERNO again.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): what `takeTurn()` (:133-214) and the `ChangeStateAction`
    /// it queues before the roll (:248-286) change, and its sets, in the game's order. ACTIVATE:
    /// "Activate" (six orbs), DIVIDER set at once with `player.currentHealth / 12 + 1` per hit
    /// (the base the game writes to `damage[2]`; the player's HP as it stands when asked), no
    /// roll. DIVIDER, INFERNO: "Deactivate" (no orb; INFERNO also upgrades the Burns), the roll.
    /// TACKLE, INFLAME, SEAR: "Activate Orb" (one more orb; at six INFERNO at once), the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            ACTIVATE => {
                Self::f_mut(g, m).orb_active_count = 6;
                let d = g.player.c.hp / 12 + 1;
                abstract_monster::set_move(g, m, DIVIDER, Intent::Attack, d, 6, true);
                return;
            }
            DIVIDER => Self::f_mut(g, m).orb_active_count = 0,
            INFERNO => {
                let f = Self::f_mut(g, m);
                f.burn_upgraded = true;
                f.orb_active_count = 0;
            }
            TACKLE | INFLAME | SEAR => {
                let f = Self::f_mut(g, m);
                f.orb_active_count += 1;
                if f.orb_active_count == 6 {
                    set_inferno(g, m);
                }
            }
            _ => return,
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `takeTurn()` (:133-214).
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            DIVIDER => {
                // Six times: a VFXAction (its GhostIgniteEffect's position draws
                // `MathUtils.random`, unseeded and cosmetic), an SFXAction (`randomBoolean()`,
                // unseeded, picks the sound key only), and a superFast hit of `damage[2]`.
                for _ in 0..6 {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                    add_to_bottom(g, Action::Sfx(SfxAction::new()));
                    damage_player(g, m, 2);
                }
                change_state_action(g, m, "Deactivate");
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            TACKLE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                damage_player(g, m, 0);
                damage_player(g, m, 0);
                change_state_action(g, m, "Activate Orb");
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            INFLAME => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let block = Self::f(g, m).strengthen_block_amt;
                add_to_bottom(
                    g,
                    Action::GainBlock(GainBlockAction::new(Some(me), Some(me), block)),
                );
                let n = Self::f(g, m).str_amount;
                let p = strength_power::new(me, n);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, n);
                add_to_bottom(g, Action::ApplyPower(a));
                change_state_action(g, m, "Activate Orb");
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            SEAR => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                damage_player(g, m, 1);
                // new Burn(), upgraded once Inferno has been used: the template, held only by
                // the action.
                let mut c = abstract_card::make_copy(CardId::Burn, &mut g.ids);
                if Self::f(g, m).burn_upgraded {
                    abstract_card::upgrade_in(g, abstract_card::CardAt::Value(&mut c));
                }
                let c = g.cards.push(c);
                let n = Self::f(g, m).sear_burn_count;
                let a = MakeTempCardInDiscardAction::new(c, n);
                add_to_bottom(g, Action::MakeTempCardInDiscard(a));
                change_state_action(g, m, "Activate Orb");
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            ACTIVATE => {
                change_state_action(g, m, "Activate");
                // The player's HP now (int division), into the shared DamageInfo the six
                // DIVIDER hits use; applyPowers() sets its output and the move's intent damage.
                let d = g.player.c.hp / 12 + 1;
                g.mons.get_mut(m).damage[2].base = d;
                abstract_monster::apply_powers(g, m);
                let base = g.mons.get(m).damage[2].base;
                abstract_monster::set_move(g, m, DIVIDER, Intent::Attack, base, 6, true);
            }
            INFERNO => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let mut i = 0;
                while i < Self::f(g, m).inferno_hits {
                    damage_player(g, m, 3);
                    i += 1;
                }
                add_to_bottom(g, Action::BurnIncrease(BurnIncreaseAction::new()));
                if !Self::f(g, m).burn_upgraded {
                    Self::f_mut(g, m).burn_upgraded = true;
                }
                change_state_action(g, m, "Deactivate");
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            // logger.info("ERROR: Default Take Turn ..."): logging
            _ => {}
        }
    }

    /// `getMove(num)` (:217-245).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        if !Self::f(g, m).activated {
            Self::f_mut(g, m).activated = true;
            cov_leaf!(g, ID, LEAF_ACTIVATE);
            abstract_monster::set_move_named(g, m, ACTIVATE, Intent::Unknown);
        } else {
            let k = Self::f(g, m).orb_active_count;
            match k {
                0 | 2 | 5 => {
                    cov_leaf!(g, ID, LEAF_ORB0 + k as usize);
                    set_sear(g, m);
                }
                1 | 4 => {
                    cov_leaf!(g, ID, LEAF_ORB0 + k as usize);
                    set_tackle(g, m);
                }
                3 => {
                    cov_leaf!(g, ID, LEAF_ORB0 + 3);
                    abstract_monster::set_move_named(g, m, INFLAME, Intent::DefendBuff);
                }
                6 => {
                    cov_leaf!(g, ID, LEAF_ORB0 + 6);
                    set_inferno(g, m);
                }
                _ => {}
            }
        }
    }

    /// `changeState(stateName)` (:248-286). "Activate": all six orbs lit, `orbActiveCount = 6`
    /// (the music, the orbs' `activate` and the body's rotation are audio and rendering).
    /// "Activate Orb": the first unlit orb lights (rendering), `orbActiveCount++`, and at six
    /// INFERNO is set at once (its RollMoveAction then sets it again). "Deactivate": no orb lit,
    /// `orbActiveCount = 0` (the sounds are audio).
    fn change_state(g: &mut Game, m: MonRef, state_name: &'static str) {
        match state_name {
            "Activate" => Self::f_mut(g, m).orb_active_count = 6,
            "Activate Orb" => {
                let f = Self::f_mut(g, m);
                f.orb_active_count += 1;
                if f.orb_active_count == 6 {
                    set_inferno(g, m);
                }
            }
            "Deactivate" => Self::f_mut(g, m).orb_active_count = 0,
            _ => {}
        }
    }

    /// `die()` (:289-301): `super.die()` and `onBossVictoryLogic()`; the shake, the rumble, the
    /// orbs' `hide` and the unlocks are cosmetic and profile.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        abstract_monster::on_boss_victory_logic(g, m);
    }

    // Overrides with no logic to port:
    //   usePreBattleAction (:118-121): the boss-seen flag (profile) and the music cache (audio)
    //   update (:304-311): rendering (the body and the orbs)
    //   render (:314-317): rendering
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/exordium/Hexaghost.java): ACTIVATE's DIVIDER damage from the
    //! player's HP (:189-195) and the orb cycle that `changeState` and `getMove` make
    //! (:217-286). Lockstep compares the moves turn by turn; this pins the whole cycle.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, SpecRoom, start_combat};
    use crate::trace::TraceOpts;

    fn hexaghost() -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(5, EncounterId::Hexaghost);
        spec.room = SpecRoom::of_encounter(EncounterId::Hexaghost);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let m = g.mons.list[0].r;
        (g, m)
    }

    #[test]
    fn activate_sets_divider_from_the_players_hp() {
        let (mut g, m) = hexaghost();
        let mo = g.mons.get(m);
        assert_eq!((mo.c.hp, mo.ty), (250, EnemyType::Boss));
        assert_eq!((mo.next_move, mo.intent), (ACTIVATE, Intent::Unknown));
        let bases: Vec<i32> = mo.damage.iter().map(|d| d.base).collect();
        assert_eq!(bases, [5, 6, -1, 2]);
        g.player.c.hp = 71;
        Hexaghost::take_turn(&mut g, m);
        // 71 / 12 + 1 = 6, six hits.
        let mo = g.mons.get(m);
        assert_eq!(mo.damage[2].base, 6);
        let mv = mo.move_.unwrap();
        assert_eq!(
            (mv.next_move, mv.intent, mv.base_damage, mv.multiplier),
            (DIVIDER, Intent::Attack, 6, 6)
        );
        assert!(mv.is_multi_damage);
    }

    /// From "Deactivate", each "Activate Orb" and the getMove after it: SEAR, TACKLE, SEAR,
    /// INFLAME, TACKLE, SEAR, then INFERNO (set by the sixth "Activate Orb" and again by its
    /// getMove), and "Deactivate" starts it over.
    #[test]
    fn the_orb_cycle() {
        let (mut g, m) = hexaghost();
        assert!(Hexaghost::f(&g, m).activated);
        Hexaghost::change_state(&mut g, m, "Activate");
        assert_eq!(Hexaghost::f(&g, m).orb_active_count, 6);
        Hexaghost::change_state(&mut g, m, "Deactivate");
        let next = |g: &Game| g.mons.get(m).move_.unwrap().next_move;
        Hexaghost::get_move(&mut g, m, 0);
        let mut moves = vec![next(&g)];
        for _ in 0..6 {
            Hexaghost::change_state(&mut g, m, "Activate Orb");
            Hexaghost::get_move(&mut g, m, 0);
            moves.push(next(&g));
        }
        assert_eq!(moves, [SEAR, TACKLE, SEAR, INFLAME, TACKLE, SEAR, INFERNO]);
        let h = &g.mons.get(m).move_history;
        assert_eq!(&h[h.len() - 2..], [INFERNO, INFERNO]);
        Hexaghost::change_state(&mut g, m, "Deactivate");
        Hexaghost::get_move(&mut g, m, 0);
        assert_eq!(next(&g), SEAR);
    }
}
