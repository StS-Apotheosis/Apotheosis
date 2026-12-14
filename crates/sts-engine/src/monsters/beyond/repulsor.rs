//! Java: com/megacrit/cardcrawl/monsters/beyond/Repulsor.java (M5, one of the Shapes).
//!
//! The A2 damage and the A7 HP are ported literally and verified by lockstep at A0 and A20 (the
//! spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};

/// `Repulsor`.
pub struct Repulsor;

/// The generated id the class registers under (`MonsterId::Repulsor`).
pub const ID: MonsterId = MonsterId::Repulsor;

crate::java_fields! {
    /// J:monsters/beyond/Repulsor.java:31-32
    pub struct Fields {
        attack_dmg: i32 = "attackDmg",
        daze_amt: i32 = "dazeAmt",
    }
}

/// `DAZE` (:29).
pub const DAZE: i8 = 1;
/// `ATTACK` (:30).
pub const ATTACK: i8 = 2;

const LEAF_ATTACK: usize = 0;
const LEAF_DAZE: usize = 1;

/// `new Repulsor(x, y)` (:34-53); the monster joins the current group. Neither field has an
/// initialiser.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Repulsor(Fields {
        attack_dmg: 0,
        daze_amt: 0,
    });
    g.mons.push_new(r, ID, 35, x, ai);
    // loadAnimation, MathUtils.random() animation time: cosmetic
    Repulsor::f_mut(g, r).daze_amt = 2;
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 31, 38);
    } else {
        abstract_monster::set_hp(g, r, 29, 35);
    }
    let attack_dmg = if g.ascension_level >= 2 { 13 } else { 11 };
    Repulsor::f_mut(g, r).attack_dmg = attack_dmg;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), attack_dmg));
    r
}

impl MonsterClass for Repulsor {
    /// Everything the class creates (Dazed through MakeTempCardInDrawPileAction, DamageAction,
    /// RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("DAZE", DAZE), ("ATTACK", ATTACK)];

    /// The A0 `getMove` leaves, in source order (:71-77).
    const AI_LEAVES: &'static [&'static str] = &["attack", "daze"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws nothing and reads `lastMove`; `takeTurn` changes no field it reads and
    /// always queues the roll: the default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:56-68). DAZE: `dazeAmt` Dazed shuffled into the draw pile
    /// (`new MakeTempCardInDrawPileAction(new Dazed(), dazeAmt, true, true)`: random spot,
    /// auto position; the template built here). ATTACK: the slow-attack animation and a
    /// DamageAction with `damage.get(0)`. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        match g.mons.get(m).next_move {
            DAZE => {
                let tmpl = abstract_card::make_copy(CardId::Dazed, &mut g.ids);
                let c = g.cards.push(tmpl);
                let n = Self::f(g, m).daze_amt;
                let a = MakeTempCardInDrawPileAction::new4(c, n, true, true);
                add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
            }
            ATTACK => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:71-77): ATTACK below 20 unless it attacked last, else DAZE.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        if num < 20 && !abstract_monster::last_move(g, m, ATTACK) {
            cov_leaf!(g, ID, LEAF_ATTACK);
            let base = g.mons.get(m).damage[0].base;
            abstract_monster::set_move_dmg(g, m, ATTACK, Intent::Attack, base);
        } else {
            cov_leaf!(g, ID, LEAF_DAZE);
            abstract_monster::set_move_named(g, m, DAZE, Intent::Debuff);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// Java-cited (J:monsters/beyond/Repulsor.java:34-53): the A2/A7 values, `dazeAmt` 2.
    #[test]
    fn constructor() {
        for (asc, hp, dmg) in [(0, 29..=35, 11), (2, 29..=35, 13), (7, 31..=38, 13)] {
            let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
            spec.ascension = asc;
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            let r = new(&mut g, 0.0, 0.0);
            let mo = g.mons.get(r);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            assert_eq!(mo.damage[0].base, dmg);
            let f = Repulsor::f(&g, r);
            assert_eq!((f.attack_dmg, f.daze_amt), (dmg, 2));
        }
    }
}
