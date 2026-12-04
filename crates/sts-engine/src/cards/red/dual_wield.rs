//! Java: com/megacrit/cardcrawl/cards/red/DualWield.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::dual_wield_action::DualWieldAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `DualWield`.
pub struct DualWield;

/// The generated id the class registers under (`CardId::DualWield`).
pub const ID: CardId = CardId::DualWield;

// `new DualWield()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DualWield {
    /// Everything it creates (DualWieldAction and its MakeTempCardInHandActions) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let a = DualWieldAction::new(Some(Creature::Player), magic);
        add_to_bottom(g, Action::DualWield(a));
    }

    /// `upgrade()` (:36-43). The description lines are text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
