//! Java: com/megacrit/cardcrawl/cards/red/Exhume.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::exhume_action::ExhumeAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Exhume`.
pub struct Exhume;

/// The generated id the class registers under (`CardId::Exhume`).
pub const ID: CardId = CardId::Exhume;

// `new Exhume()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Exhume {
    /// Ported in full (M2, T3).
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Exhume(ExhumeAction::new(false)));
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
