//! Java: com/megacrit/cardcrawl/cards/green/ToolsOfTheTrade.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::tools_of_the_trade_power;

/// `ToolsOfTheTrade`.
pub struct ToolsOfTheTrade;

/// The generated id the class registers under (`CardId::ToolsOfTheTrade`).
pub const ID: CardId = CardId::ToolsOfTheTrade;

// `new ToolsOfTheTrade()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ToolsOfTheTrade {
    /// Everything it creates (ApplyPowerAction, ToolsOfTheTradePower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let power = tools_of_the_trade_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), power, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:35-40).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
