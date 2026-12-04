//! Java: com/megacrit/cardcrawl/cards/green/PhantasmalKiller.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::phantasmal_power;

/// `PhantasmalKiller`.
pub struct PhantasmalKiller;

/// The generated id the class registers under (`CardId::PhantasmalKiller`).
pub const ID: CardId = CardId::PhantasmalKiller;

// `new PhantasmalKiller()` (:15-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for PhantasmalKiller {
    /// Everything it creates (PhantasmalPower through ApplyPowerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let pw = phantasmal_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), pw, 1);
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
