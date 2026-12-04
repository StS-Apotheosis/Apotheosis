//! Java: com/megacrit/cardcrawl/cards/blue/MachineLearning.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

use crate::powers::draw_power;
/// `MachineLearning`.
pub struct MachineLearning;

/// The generated id the class registers under (`CardId::MachineLearning`).
pub const ID: CardId = CardId::MachineLearning;

// `new MachineLearning()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for MachineLearning {
    /// Everything it creates (ApplyPowerAction, DrawPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        // :33, `new DrawPower(p, this.magicNumber)`: the constructor moves `gameHandSize`
        let power = draw_power::new(g, Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:37-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.is_innate = true;
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
