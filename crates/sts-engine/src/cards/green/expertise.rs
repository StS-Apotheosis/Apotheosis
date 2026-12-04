//! Java: com/megacrit/cardcrawl/cards/green/Expertise.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::expertise_action::ExpertiseAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Expertise`.
pub struct Expertise;

/// The generated id the class registers under (`CardId::Expertise`).
pub const ID: CardId = CardId::Expertise;

// `new Expertise()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Expertise {
    /// Everything it creates (ExpertiseAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let a = ExpertiseAction::new(Some(Creature::Player), magic);
        add_to_bottom(g, Action::Expertise(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
