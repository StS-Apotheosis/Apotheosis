//! Java: com/megacrit/cardcrawl/cards/colorless/Magnetism.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::magnetism_power;

/// `Magnetism`.
pub struct Magnetism;

/// The generated id the class registers under (`CardId::Magnetism`).
pub const ID: CardId = CardId::Magnetism;

// `new Magnetism()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Magnetism {
    /// Ported in full (M3 track X): everything it creates (ApplyPowerAction, MagnetismPower) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `ApplyPowerAction(p, p, MagnetismPower(p, magicNumber), magicNumber)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let magic = g.cards[c].magic;
        let pw = magnetism_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
