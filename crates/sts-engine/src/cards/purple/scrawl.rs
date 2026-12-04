//! Java: com/megacrit/cardcrawl/cards/purple/Scrawl.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::expertise_action::ExpertiseAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Scrawl`.
pub struct Scrawl;

/// The generated id the class registers under (`CardId::Scrawl`).
pub const ID: CardId = CardId::Scrawl;

// `new Scrawl()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Scrawl {
    /// Everything it creates (ExpertiseAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // :31 `addToBot(new ExpertiseAction(p, 10))`: the literal 10, not magicNumber.
        let a = ExpertiseAction::new(Some(Creature::Player), 10);
        add_to_bottom(g, Action::Expertise(a));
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
