//! Java: com/megacrit/cardcrawl/cards/colorless/GoodInstincts.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `GoodInstincts`.
pub struct GoodInstincts;

/// The generated id the class registers under (`CardId::GoodInstincts`).
pub const ID: CardId = CardId::GoodInstincts;

// `new GoodInstincts()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for GoodInstincts {
    /// Ported in full (M3 track X): everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
    }

    /// `upgrade()` (:35-40).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
