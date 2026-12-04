//! Java: com/megacrit/cardcrawl/cards/green/Setup.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::setup_action::SetupAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Setup`.
pub struct Setup;

/// The generated id the class registers under (`CardId::Setup`).
pub const ID: CardId = CardId::Setup;

// `new Setup()` (:14-26): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Setup {
    /// Everything it creates (SetupAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:29-31).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Setup(SetupAction::new())); // :30
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:34-36): the constructor (`new`)
}
