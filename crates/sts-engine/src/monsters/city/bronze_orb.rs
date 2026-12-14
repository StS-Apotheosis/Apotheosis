//! Java: com/megacrit/cardcrawl/monsters/city/BronzeOrb.java (M5, the Bronze Automaton's orbs).
//!
//! The A9 HP is ported literally and verified by lockstep at A0 and A20 (the spec's
//! `ascension`). Stasis is ApplyStasisAction (core), which builds StasisPower through the
//! constructor this class passes.

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::apply_stasis_action::ApplyStasisAction;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{PowerCardCtor, stasis_power};
use crate::{rng, site};

/// `BronzeOrb`.
pub struct BronzeOrb;

/// The generated id the class registers under (`MonsterId::BronzeOrb`).
pub const ID: MonsterId = MonsterId::BronzeOrb;

crate::java_fields! {
    /// J:monsters/city/BronzeOrb.java:35-36. `count` (0 or 1, the orb's spawn order) only picks
    /// the direction of the bobbing in `update()` (render); it is still a declared field.
    pub struct Fields {
        used_stasis: bool = "usedStasis",
        count: i32 = "count",
    }
}

/// `BEAM` (:32).
pub const BEAM: i8 = 1;
/// `SUPPORT_BEAM` (:33).
pub const SUPPORT_BEAM: i8 = 2;
/// `STASIS` (:34).
pub const STASIS: i8 = 3;

const LEAF_STASIS: usize = 0;
const LEAF_GE70_SUPPORT_BEAM: usize = 1;
const LEAF_BEAM: usize = 2;
const LEAF_SUPPORT_BEAM_AFTER_TWO_BEAMS: usize = 3;

/// `new BronzeOrb(x, y, count)` (:38-59); the monster joins the current group (the Automaton's
/// SPAWN_ORBS detaches it for its SpawnMonsterAction). Two `monsterHpRng` draws: `super(…)`'s max
/// HP argument `monsterHpRng.random(52, 58)` (whatever the ascension), then `setHp`. `offsetX` is
/// `x`; `y` is only `drawY` (never dumped).
pub fn new(g: &mut Game, x: f32, _y: f32, count: i32) -> MonRef {
    let r = g.mons.alloc_ref();
    let max_health = rng!(
        g,
        MonsterHpRng.random_range(52, 58),
        site!("BronzeOrb#<init>")
    );
    // The field initialiser `usedStasis = false` runs after `super(...)`; `count` has none.
    let ai = MonsterAi::BronzeOrb(Fields {
        used_stasis: false,
        count: 0,
    });
    g.mons.push_new(r, ID, max_health, x, ai);
    if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 54, 60);
    } else {
        abstract_monster::set_hp(g, r, 52, 58);
    }
    BronzeOrb::f_mut(g, r).count = count;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), 8));
    r
}

/// `AbstractDungeon.getMonsters().getMonster(id)` (J:monsters/MonsterGroup.java:104-113): the
/// first listed monster of the class (dead or not), else null (the log line is logging).
fn get_monster(g: &Game, id: MonsterId) -> Option<MonRef> {
    g.mons.list.iter().find(|m| m.id == id).map(|m| m.r)
}

impl MonsterClass for BronzeOrb {
    /// Everything the class creates (ApplyStasisAction and StasisPower, its MakeTempCard
    /// actions, DamageAction, GainBlockAction, SFXAction, RollMoveAction, the VFX placeholders)
    /// is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("BEAM", BEAM),
        ("SUPPORT_BEAM", SUPPORT_BEAM),
        ("STASIS", STASIS),
    ];

    /// The A0 `getMove` leaves, in source order (:92-103).
    const AI_LEAVES: &'static [&'static str] = &[
        "stasis",
        "ge70_support_beam",
        "beam",
        "support_beam_after_two_beams",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing inside and reads the history and `usedStasis`, which only it
    /// writes, on the STASIS path alone. `takeTurn` changes no field it reads and always queues
    /// the roll: the default `script_after`. Under Runic Dome a belief's STASIS outcome holds
    /// `usedStasis` and the others do not, which `move_dist::as_if` swaps whole: right here,
    /// since nothing else writes the class's fields.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:62-79). BEAM: a SFXAction, the border flash and the laser (VFX), the
    /// DamageAction with `damage.get(0)`. SUPPORT_BEAM: 12 Block for the group's first Bronze
    /// Automaton, from this orb. STASIS: ApplyStasisAction (with StasisPower's constructor).
    /// Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            BEAM => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            SUPPORT_BEAM => {
                let target = get_monster(g, MonsterId::BronzeAutomaton).map(Creature::Monster);
                let a = GainBlockAction::new(target, Some(me), 12);
                add_to_bottom(g, Action::GainBlock(a));
            }
            STASIS => {
                let a = ApplyStasisAction::new(me, PowerCardCtor(stasis_power::new));
                add_to_bottom(g, Action::ApplyStasis(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:92-103): Stasis once, at 25 or above; else Support Beam at 70 or above
    /// unless it was the last two moves; else Beam unless it was the last two moves; else Support
    /// Beam.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if !Self::f(g, m).used_stasis && num >= 25 {
            cov_leaf!(g, ID, LEAF_STASIS);
            abstract_monster::set_move_named(g, m, STASIS, Intent::StrongDebuff);
            Self::f_mut(g, m).used_stasis = true;
        } else if num >= 70 && !abstract_monster::last_two_moves(g, m, SUPPORT_BEAM) {
            cov_leaf!(g, ID, LEAF_GE70_SUPPORT_BEAM);
            abstract_monster::set_move_named(g, m, SUPPORT_BEAM, Intent::Defend);
        } else if !abstract_monster::last_two_moves(g, m, BEAM) {
            cov_leaf!(g, ID, LEAF_BEAM);
            abstract_monster::set_move_dmg(g, m, BEAM, Intent::Attack, 8);
        } else {
            cov_leaf!(g, ID, LEAF_SUPPORT_BEAM_AFTER_TWO_BEAMS);
            abstract_monster::set_move_named(g, m, SUPPORT_BEAM, Intent::Defend);
        }
    }

    // Overrides with no logic to port:
    //   update (:82-89): `super.update()` (the frame's base update), then `animY` from the wall
    //     clock, its sign by `count` (the bobbing): render
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/city/BronzeOrb.java): the constructor's two draws and values, and
    //! `getMove`'s leaves.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game(ascension: i32) -> Game {
        let mut spec = CombatSpec::ironclad_starter(4, EncounterId::Cultist);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    /// :38-59: two `monsterHpRng` draws, the A9 range, `count`, Beam's 8, `offsetX` = x.
    #[test]
    fn constructor() {
        for (asc, hp) in [(0, 52..=58), (8, 52..=58), (9, 54..=60), (20, 54..=60)] {
            let mut g = game(asc);
            let n = g.rng.monster_hp.counter;
            let r = new(&mut g, -300.0, 200.0, 1);
            assert_eq!(g.rng.monster_hp.counter, n + 2);
            let mo = g.mons.get(r);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!(mo.c.hp, mo.c.max_hp);
            assert_eq!(mo.damage.len(), 1);
            assert_eq!(mo.damage[0].base, 8);
            assert_eq!(
                BronzeOrb::f(&g, r),
                &Fields {
                    used_stasis: false,
                    count: 1
                }
            );
            let cultist_x = g.mons.list[0].c.draw_x;
            assert!(mo.c.draw_x < cultist_x);
        }
    }

    /// :92-103: Stasis at 25 or above once only; then Support Beam at 70 or above (not three
    /// times running), Beam below (not three times running).
    #[test]
    fn get_move_leaves() {
        let mut g = game(0);
        let r = new(&mut g, -300.0, 200.0, 0);
        let next = |g: &Game| g.mons.get(r).move_.unwrap().next_move;
        BronzeOrb::get_move(&mut g, r, 24);
        assert_eq!(next(&g), BEAM);
        assert!(!BronzeOrb::f(&g, r).used_stasis);
        BronzeOrb::get_move(&mut g, r, 25);
        assert_eq!(next(&g), STASIS);
        assert!(BronzeOrb::f(&g, r).used_stasis);
        BronzeOrb::get_move(&mut g, r, 99);
        assert_eq!(next(&g), SUPPORT_BEAM);
        BronzeOrb::get_move(&mut g, r, 70);
        assert_eq!(next(&g), SUPPORT_BEAM);
        BronzeOrb::get_move(&mut g, r, 99);
        assert_eq!(next(&g), BEAM, "Support Beam twice running");
        BronzeOrb::get_move(&mut g, r, 10);
        assert_eq!(next(&g), BEAM);
        BronzeOrb::get_move(&mut g, r, 10);
        assert_eq!(next(&g), SUPPORT_BEAM, "Beam twice running");
        let mv = g.mons.get(r).move_.unwrap();
        assert_eq!((mv.intent, mv.base_damage), (Intent::Defend, -1));
    }
}
