//! Java: com/megacrit/cardcrawl/cards/red/Armaments.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::armaments_action::ArmamentsAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Armaments`.
pub struct Armaments;

/// The generated id the class registers under (`CardId::Armaments`).
pub const ID: CardId = CardId::Armaments;

// `new Armaments()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Armaments {
    /// Ported in full (M2, T3).
    const PORTED: bool = true;

    /// `use(p, m)` (:31-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let (block, upgraded) = (g.cards[c].block, g.cards[c].upgraded);
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        add_to_bottom(g, Action::Armaments(ArmamentsAction::new(upgraded)));
    }

    /// `upgrade()` (:37-43): the description is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
