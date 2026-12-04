//! Java: com/megacrit/cardcrawl/cards/red/Impervious.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Impervious`.
pub struct Impervious;

/// The generated id the class registers under (`CardId::Impervious`).
pub const ID: CardId = CardId::Impervious;

// `new Impervious()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Impervious {
    /// Everything it creates (GainBlockAction) is ported; `exhaust` is the dumped constructor
    /// flag, which `UseCardAction` reads.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 10);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
