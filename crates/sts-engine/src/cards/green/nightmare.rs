//! Java: com/megacrit/cardcrawl/cards/green/Nightmare.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::nightmare_action::NightmareAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Nightmare`.
pub struct Nightmare;

/// The generated id the class registers under (`CardId::NightTerror`).
pub const ID: CardId = CardId::NightTerror;

// `new Nightmare()` (:14-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Nightmare {
    /// Everything it creates (NightmareAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::Nightmare(NightmareAction::new(p, p, magic)));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
