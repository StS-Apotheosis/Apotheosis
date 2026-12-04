//! Java: com/megacrit/cardcrawl/cards/blue/ReinforcedBody.java

use crate::actions::Action;
use crate::actions::defect::reinforced_body_action::ReinforcedBodyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `ReinforcedBody`.
pub struct ReinforcedBody;

/// The generated id the class registers under (`CardId::ReinforcedBody`).
pub const ID: CardId = CardId::ReinforcedBody;

// `new ReinforcedBody()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ReinforcedBody {
    /// Everything it creates (ReinforcedBodyAction, GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // The X-cost pattern (`WhirlwindAction`'s module docs).
        let card = &g.cards[c];
        let a = ReinforcedBodyAction::new(
            Some(Creature::Player),
            card.block,
            card.free_to_play_once,
            card.energy_on_use,
        );
        add_to_bottom(g, Action::ReinforcedBody(a));
    }

    /// `upgrade()` (:35-40).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
