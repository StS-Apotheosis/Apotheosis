//! Java: com/megacrit/cardcrawl/cards/red/ShrugItOff.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `ShrugItOff`.
pub struct ShrugItOff;

/// The generated id the class registers under (`CardId::ShrugItOff`).
pub const ID: CardId = CardId::ShrugItOff;

// `new ShrugItOff()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ShrugItOff {
    /// Everything it creates (GainBlockAction, DrawCardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-34). `new DrawCardAction(p, 1)` is `this(p, 1, false)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
        let d = DrawCardAction::new(g, p, 1, false);
        add_to_bottom(g, Action::DrawCard(d));
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:37-39): the constructor (`new`)
}
