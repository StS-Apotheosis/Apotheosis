//! Java: com/megacrit/cardcrawl/cards/blue/StaticDischarge.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::static_discharge_power;

/// `StaticDischarge`.
pub struct StaticDischarge;

/// The generated id the class registers under (`CardId::StaticDischarge`).
pub const ID: CardId = CardId::StaticDischarge;

// `new StaticDischarge()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for StaticDischarge {
    /// Everything it creates (ApplyPowerAction, StaticDischargePower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let power = static_discharge_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:42-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:37-39): the constructor (`new`)
}
