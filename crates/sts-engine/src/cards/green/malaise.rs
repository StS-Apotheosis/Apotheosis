//! Java: com/megacrit/cardcrawl/cards/green/Malaise.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::malaise_action::MalaiseAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Malaise`.
pub struct Malaise;

/// The generated id the class registers under (`CardId::Malaise`).
pub const ID: CardId = CardId::Malaise;

// `new Malaise()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Malaise {
    /// Everything it creates (MalaiseAction, StrengthPower, WeakPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // The X-cost pattern (`WhirlwindAction`'s module docs).
        let card = &g.cards[c];
        let a = MalaiseAction::new(
            Some(Creature::Player),
            m.map(Creature::Monster),
            card.upgraded,
            card.free_to_play_once,
            card.energy_on_use,
        );
        add_to_bottom(g, Action::Malaise(a));
    }

    /// `upgrade()` (:35-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // rawDescription = UPGRADE_DESCRIPTION; initializeDescription(): text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
