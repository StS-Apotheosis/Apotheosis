//! Java: com/megacrit/cardcrawl/cards/colorless/SadisticNature.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::sadistic_power;

/// `SadisticNature`.
pub struct SadisticNature;

/// The generated id the class registers under (`CardId::SadisticNature`).
pub const ID: CardId = CardId::SadisticNature;

// `new SadisticNature()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SadisticNature {
    /// Ported in full (M3 track X): everything it creates (ApplyPowerAction, SadisticPower) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `ApplyPowerAction(p, p, SadisticPower(p, magicNumber), magicNumber)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let magic = g.cards[c].magic;
        let pw = sadistic_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
