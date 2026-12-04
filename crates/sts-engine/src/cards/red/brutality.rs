//! Java: com/megacrit/cardcrawl/cards/red/Brutality.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::brutality_power;

/// `Brutality`.
pub struct Brutality;

/// The generated id the class registers under (`CardId::Brutality`).
pub const ID: CardId = CardId::Brutality;

// `new Brutality()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Brutality {
    /// Everything it creates (ApplyPowerAction, BrutalityPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let power = brutality_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), power, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:35-42): Brutality+ is innate; the description is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.is_innate = true;
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
