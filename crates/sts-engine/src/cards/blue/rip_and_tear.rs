//! Java: com/megacrit/cardcrawl/cards/blue/RipAndTear.java

use crate::actions::Action;
use crate::actions::defect::new_rip_and_tear_action::NewRipAndTearAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `RipAndTear`.
pub struct RipAndTear;

/// The generated id the class registers under (`CardId::RipAndTear`).
pub const ID: CardId = CardId::RipAndTear;

// `new RipAndTear()` (:14-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for RipAndTear {
    /// Everything it creates (NewRipAndTearAction and the DamageAction it queues) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :33-35, `magicNumber` read at each test.
        let mut i = 0;
        while i < g.cards[c].magic {
            let a = NewRipAndTearAction::new(c);
            add_to_bottom(g, Action::NewRipAndTear(a));
            i += 1;
        }
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
