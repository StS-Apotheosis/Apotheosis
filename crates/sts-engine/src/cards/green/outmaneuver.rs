//! Java: com/megacrit/cardcrawl/cards/green/Outmaneuver.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::energized_power;

/// `Outmaneuver`.
pub struct Outmaneuver;

/// The generated id the class registers under (`CardId::Outmaneuver`).
pub const ID: CardId = CardId::Outmaneuver;

// `new Outmaneuver()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Outmaneuver {
    /// Everything it creates (EnergizedPower through ApplyPowerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        // :31-35: 2 energy, 3 upgraded
        let n = if !g.cards[c].upgraded { 2 } else { 3 };
        let pw = energized_power::new(Creature::Player, n);
        let a = ApplyPowerAction::new(g, p, p, pw, n);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:39-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // :42-43 rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
