//! Java: com/megacrit/cardcrawl/cards/blue/Electrodynamics.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;
use crate::orbs;
use crate::powers::electro_power;

/// `Electrodynamics`.
pub struct Electrodynamics;

/// The generated id the class registers under (`CardId::Electrodynamics`).
pub const ID: CardId = CardId::Electrodynamics;

// `new Electrodynamics()` (:18-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Electrodynamics {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:35-44).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :35 `!p.hasPower("Electrodynamics")`: true, no power has that id (ElectroPower's is
        // "Electro"), so the power is applied at every play; a second one stacks nothing (its
        // amount is -1).
        let power = electro_power::new(Creature::Player);
        // The three-argument ApplyPowerAction: the stack amount is the power's amount.
        let stack_amount = power.amount;
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            stack_amount,
        );
        add_to_bottom(g, Action::ApplyPower(a));
        for _ in 0..g.cards[c].magic {
            let orb = orbs::new(g, OrbId::Lightning);
            add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
        }
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
