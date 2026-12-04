//! Java: com/megacrit/cardcrawl/cards/purple/SimmeringFury.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::{draw_card_next_turn_power, wrath_next_turn_power};

/// `SimmeringFury`.
pub struct SimmeringFury;

/// The generated id the class registers under (`CardId::Vengeance`).
pub const ID: CardId = CardId::Vengeance;

// `new SimmeringFury()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SimmeringFury {
    /// Everything it creates (WrathNextTurnPower and DrawCardNextTurnPower through
    /// ApplyPowerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :34 the three-argument ApplyPowerAction stacks the power's own `amount` (-1).
        let power = wrath_next_turn_power::new(Creature::Player);
        let amount = power.amount;
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            amount,
        );
        add_to_bottom(g, Action::ApplyPower(a));
        // :35
        let magic = g.cards[c].magic;
        let power = draw_card_next_turn_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
