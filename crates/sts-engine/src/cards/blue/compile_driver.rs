//! Java: com/megacrit/cardcrawl/cards/blue/CompileDriver.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::defect::compile_driver_action::CompileDriverAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `CompileDriver`.
pub struct CompileDriver;

/// The generated id the class registers under (`CardId::CompileDriver`).
pub const ID: CardId = CardId::CompileDriver;

// `new CompileDriver()` (:17-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for CompileDriver {
    /// Ported in full (the multi-character port's wave unit D-m20-25).
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let magic = card.magic;
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        let a = CompileDriverAction::new(Some(Creature::Player), magic);
        add_to_bottom(g, Action::CompileDriver(a));
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
