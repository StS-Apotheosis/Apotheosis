//! Java: com/megacrit/cardcrawl/cards/green/InfiniteBlades.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::infinite_blades_power;

/// `InfiniteBlades`.
pub struct InfiniteBlades;

/// The generated id the class registers under (`CardId::InfiniteBlades`).
pub const ID: CardId = CardId::InfiniteBlades;

// `new InfiniteBlades()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for InfiniteBlades {
    /// Everything it creates (InfiniteBladesPower through ApplyPowerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let pw = infinite_blades_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), pw, 1);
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
