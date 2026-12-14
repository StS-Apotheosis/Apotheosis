//! Java: com/megacrit/cardcrawl/monsters/city/TorchHead.java (M5, The Collector's minions).
//!
//! The A9 HP is ported literally and verified by lockstep at A0 and A20 (the spec's
//! `ascension`). Its one move, Tackle, is set again by a SetMoveAction after each attack (there
//! is no RollMoveAction).

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::{rng, site};

/// `TorchHead`.
pub struct TorchHead;

/// The generated id the class registers under (`MonsterId::TorchHead`).
pub const ID: MonsterId = MonsterId::TorchHead;

// Fields the oracle gate's `UNDECLARED_ALLOWED` (xtask/src/oracle_gate.rs) lists,
// with its reason, so not declared:
//   fireTimer: float

/// `TACKLE` (:29).
pub const TACKLE: i8 = 1;

const LEAF_TACKLE: usize = 0;

/// `new TorchHead(x, y)` (:33-45); the monster joins the current group (The Collector detaches
/// it for its SpawnMonsterAction). Two `monsterHpRng` draws: `super(…)`'s max HP argument
/// `monsterHpRng.random(38, 40)` (whatever the ascension), then `setHp`. Between them the
/// constructor sets Tackle (a first `moveHistory` entry) and adds its DamageInfo. `offsetX` is
/// `x`; `y` is only `drawY` (never dumped).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let max_health = rng!(
        g,
        MonsterHpRng.random_range(38, 40),
        site!("TorchHead#<init>")
    );
    g.mons
        .push_new(r, ID, max_health, x, MonsterAi::TorchHead(NoFields {}));
    abstract_monster::set_move_dmg(g, r, TACKLE, Intent::Attack, 7);
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), 7));
    // loadAnimation, the idle track's MathUtils.random() time: cosmetic
    if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 40, 45);
    } else {
        abstract_monster::set_hp(g, r, 38, 40);
    }
    r
}

impl MonsterClass for TorchHead {
    /// Everything the class creates (DamageAction, SetMoveAction, the attack animation) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("TACKLE", TACKLE)];

    /// The A0 `getMove` leaves, in source order (:77-79): always TACKLE.
    const AI_LEAVES: &'static [&'static str] = &["tackle"];

    /// Audited (`crate::move_dist`, "Auditing a class"): one move. The constructor sets it (a set
    /// the player sees: the Torch Head appears), the spawn's roll sets it again, and `takeTurn`
    /// sets it by a `SetMoveAction` (no roll, no draw): [`TorchHead::script_after`].
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): `takeTurn()`'s set (:54), inside its TACKLE case as there:
    /// TACKLE again, the literal 7.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move == TACKLE {
            abstract_monster::set_move_dmg(g, m, TACKLE, Intent::Attack, 7);
        }
    }

    /// `takeTurn()` (:48-56). TACKLE: the slow-attack animation, the DamageAction with
    /// `damage.get(0)`, then `SetMoveAction(this, 1, ATTACK, 7)`.
    fn take_turn(g: &mut Game, m: MonRef) {
        if g.mons.get(m).next_move == TACKLE {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
            let a = DamageAction::new(
                g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx: 0 },
            );
            add_to_bottom(g, Action::Damage(a));
            let a = SetMoveAction::new_dmg(m, TACKLE, Intent::Attack, 7);
            add_to_bottom(g, Action::SetMove(a));
        }
    }

    /// `getMove(num)` (:77-79).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, LEAF_TACKLE);
        abstract_monster::set_move_dmg(g, m, TACKLE, Intent::Attack, 7);
    }

    // Overrides with no logic to port:
    //   update (:59-74): `super.update()` (the frame's base update), then `fireTimer`, paced by
    //     `getDeltaTime`, spawning the torch's fire effect: render
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/city/TorchHead.java).

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// :33-45: two `monsterHpRng` draws, the A9 range, Tackle set in the constructor (one
    /// history entry), its DamageInfo of 7.
    #[test]
    fn constructor() {
        for (asc, hp) in [(0, 38..=40), (8, 38..=40), (9, 40..=45), (20, 40..=45)] {
            let mut spec = CombatSpec::ironclad_starter(6, EncounterId::Cultist);
            spec.ascension = asc;
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
            let n = g.rng.monster_hp.counter;
            let r = new(&mut g, -285.0, 0.0);
            assert_eq!(g.rng.monster_hp.counter, n + 2);
            let mo = g.mons.get(r);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!(mo.move_history, vec![TACKLE]);
            let mv = mo.move_.unwrap();
            assert_eq!(
                (mv.next_move, mv.intent, mv.base_damage),
                (TACKLE, Intent::Attack, 7)
            );
            assert_eq!(mo.damage.len(), 1);
            assert_eq!(mo.damage[0].base, 7);
        }
    }
}
