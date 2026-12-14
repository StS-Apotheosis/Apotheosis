//! Java: com/megacrit/cardcrawl/monsters/exordium/GremlinWizard.java. The A2/A7/A17 branches
//! are ported literally and verified by lockstep (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::escape_action::EscapeAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::abstract_monster::{self, ESCAPE};
use crate::monsters::{MonRef, MonsterAi, MonsterClass};

/// `GremlinWizard`.
pub struct GremlinWizard;

/// The generated id the class registers under (`MonsterId::GremlinWizard`).
pub const ID: MonsterId = MonsterId::GremlinWizard;

crate::java_fields! {
    /// J:monsters/exordium/GremlinWizard.java:33
    pub struct Fields {
        current_charge: i32 = "currentCharge",
    }
}

/// `DOPE_MAGIC` (:34).
pub const DOPE_MAGIC: i8 = 1;
/// `CHARGE` (:35).
pub const CHARGE: i8 = 2;

/// `new GremlinWizard(x, y)` (:37-56); the monster joins the current group at offset
/// `x - 35.0F` (:38). `currentCharge` starts at 1 (:33). One `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    g.mons.push_new(
        r,
        ID,
        25,
        x - 35.0,
        MonsterAi::GremlinWizard(Fields { current_charge: 1 }),
    );
    // dialogX, dialogY: text position
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 22, 26);
    } else {
        abstract_monster::set_hp(g, r, 21, 25);
    }
    let dmg = if g.ascension_level >= 2 { 30 } else { 25 };
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), dmg));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

/// `playSfx()` (:92-99): one `SFXAction` at the bottom, its key picked by the unseeded
/// `MathUtils.random(1)` (the key is not kept).
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

impl MonsterClass for GremlinWizard {
    /// Everything it creates (DamageAction, SetMoveAction, EscapeAction) is ported (T5).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("DOPE_MAGIC", DOPE_MAGIC), ("CHARGE", CHARGE)];

    /// The A0 `getMove` leaves, in source order (the names behind `cov_leaf!`).
    const AI_LEAVES: &'static [&'static str] = &["CHARGE"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll:
    /// CHARGE, no draw but the roll's); every later move is `takeTurn`'s own set, without a draw,
    /// at once or by a `SetMoveAction`, by `currentCharge` ([`GremlinWizard::script_after`]). No
    /// trigger sets a move.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): what `takeTurn()` (:59-90) changes and its sets, in its
    /// order. DOPE_MAGIC: `currentCharge = 0`, then DOPE_MAGIC again at A17, else CHARGE. CHARGE:
    /// `currentCharge++`, then DOPE_MAGIC at the third charge, else CHARGE. ESCAPE first if
    /// `escapeNext` (never true: nothing in the jar calls `escapeNext()`). ESCAPE: it is gone (the
    /// game sets ESCAPE once more on the escaping gremlin).
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            DOPE_MAGIC => {
                Self::f_mut(g, m).current_charge = 0;
                if g.mons.get(m).escape_next {
                    abstract_monster::set_move_named(g, m, ESCAPE, Intent::Escape);
                } else if g.ascension_level >= 17 {
                    let dmg = g.mons.get(m).damage[0].base;
                    abstract_monster::set_move_dmg(g, m, DOPE_MAGIC, Intent::Attack, dmg);
                } else {
                    abstract_monster::set_move_named(g, m, CHARGE, Intent::Unknown);
                }
            }
            CHARGE => {
                Self::f_mut(g, m).current_charge += 1;
                if g.mons.get(m).escape_next {
                    abstract_monster::set_move_named(g, m, ESCAPE, Intent::Escape);
                } else if Self::f(g, m).current_charge == 3 {
                    let dmg = g.mons.get(m).damage[0].base;
                    abstract_monster::set_move_dmg(g, m, DOPE_MAGIC, Intent::Attack, dmg);
                } else {
                    abstract_monster::set_move_named(g, m, CHARGE, Intent::Unknown);
                }
            }
            _ => {}
        }
    }

    /// `takeTurn()` (:59-90). DOPE_MAGIC: `currentCharge = 0`, the attack (no animation action),
    /// then ESCAPE if `escapeNext`, DOPE_MAGIC again at A17, else CHARGE (`setMove`). CHARGE:
    /// `currentCharge++` and a `TextAboveCreatureAction`; then ESCAPE if `escapeNext`; at the
    /// third charge `playSfx`, a `TalkAction` and `SetMoveAction` to DOPE_MAGIC; else CHARGE
    /// again. ESCAPE (99): the speech bubble (cosmetic), `EscapeAction`, ESCAPE again;
    /// unreachable in M2 (`escapeNext` stays false, see the comments at the end of the file).
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            DOPE_MAGIC => {
                Self::f_mut(g, m).current_charge = 0;
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                if g.mons.get(m).escape_next {
                    let a = SetMoveAction::new(m, ESCAPE, Intent::Escape);
                    add_to_bottom(g, Action::SetMove(a));
                } else if g.ascension_level >= 17 {
                    let dmg = g.mons.get(m).damage[0].base;
                    abstract_monster::set_move_dmg(g, m, DOPE_MAGIC, Intent::Attack, dmg);
                } else {
                    abstract_monster::set_move_named(g, m, CHARGE, Intent::Unknown);
                }
            }
            CHARGE => {
                Self::f_mut(g, m).current_charge += 1;
                add_to_bottom(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
                if g.mons.get(m).escape_next {
                    let a = SetMoveAction::new(m, ESCAPE, Intent::Escape);
                    add_to_bottom(g, Action::SetMove(a));
                } else if Self::f(g, m).current_charge == 3 {
                    play_sfx(g);
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                    let dmg = g.mons.get(m).damage[0].base;
                    let a = SetMoveAction::new_dmg(m, DOPE_MAGIC, Intent::Attack, dmg);
                    add_to_bottom(g, Action::SetMove(a));
                } else {
                    abstract_monster::set_move_named(g, m, CHARGE, Intent::Unknown);
                }
            }
            ESCAPE => {
                // SpeechBubble (effectList): cosmetic
                add_to_bottom(g, Action::Escape(EscapeAction::new(m)));
                let a = SetMoveAction::new(m, ESCAPE, Intent::Escape);
                add_to_bottom(g, Action::SetMove(a));
            }
            _ => {}
        }
    }

    /// `die()` (:113-116): `super.die()`, then the death sound (cosmetic).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }

    /// `getMove(num)` (:127-129): always CHARGE.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        abstract_monster::set_move_named(g, m, CHARGE, Intent::Unknown);
    }
}

// `escapeNext()` (:119-124) is not wired: no class in the jar calls `escapeNext()` (GremlinLeader,
// Act 2 and M5, queues `EscapeAction` on its minions directly), so `escapeNext` never becomes
// true. `deathReact()` (:132-138) keeps the base (empty) `MonsterClass::death_react`: its only
// caller is `BanditBear.die()` (Act 2 "Masked Bandits"), which never shares a room with a gremlin.
