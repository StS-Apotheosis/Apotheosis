//! Java: com/megacrit/cardcrawl/cards/purple/Perseverance.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Perseverance`.
pub struct Perseverance;

/// The generated id the class registers under (`CardId::Perseverance`).
pub const ID: CardId = CardId::Perseverance;

// `new Perseverance()` (:14-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Perseverance {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `onRetained()` (:33-35).
    fn on_retained(g: &mut Game, c: CardRef) {
        let magic = g.cards[c].magic;
        abstract_card::upgrade_block(&mut g.cards[c], magic);
    }

    /// `use(p, m)` (:38-40).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
    }

    /// `upgrade()` (:43-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 2);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
