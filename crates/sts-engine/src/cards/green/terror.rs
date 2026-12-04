//! Java: com/megacrit/cardcrawl/cards/green/Terror.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::vulnerable_power;

/// `Terror`.
pub struct Terror;

/// The generated id the class registers under (`CardId::Terror`).
pub const ID: CardId = CardId::Terror;

// `new Terror()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Terror {
    /// Everything it creates (ApplyPowerAction, VulnerablePower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33): `new VulnerablePower(m, 99, false)`, amount 99.
    fn use_(g: &mut Game, _c: CardRef, m: Option<MonRef>) {
        let target = m.map(Creature::Monster);
        let owner = target.expect("Terror targets an enemy");
        let v = vulnerable_power::new(g, owner, 99, false);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), v, 99);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:36-41): the cost goes to 0.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
