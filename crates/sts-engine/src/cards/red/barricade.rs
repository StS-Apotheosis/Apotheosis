//! Java: com/megacrit/cardcrawl/cards/red/Barricade.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::{CardId, PowerId};
use crate::monsters::MonRef;
use crate::powers::barricade_power;

/// `Barricade`.
pub struct Barricade;

/// The generated id the class registers under (`CardId::Barricade`).
pub const ID: CardId = CardId::Barricade;

// `new Barricade()` (:16-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Barricade {
    const PORTED: bool = true;

    /// `use(p, m)` (:31-44): the power is applied only if the player has none yet; the
    /// three-argument `ApplyPowerAction` stacks the power's own `amount` (-1).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // :32-39: the first "Barricade" in `p.powers`.
        let power_exists = has_power(g, Creature::Player, PowerId::Barricade);
        if !power_exists {
            let power = barricade_power::new(Creature::Player);
            let amount = power.amount;
            let a = ApplyPowerAction::new(
                g,
                Some(Creature::Player),
                Some(Creature::Player),
                power,
                amount,
            );
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
