//! Java: com/megacrit/cardcrawl/cards/blue/GeneticAlgorithm.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::defect::increase_misc_action::IncreaseMiscAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `GeneticAlgorithm`.
pub struct GeneticAlgorithm;

/// The generated id the class registers under (`CardId::GeneticAlgorithm`).
pub const ID: CardId = CardId::GeneticAlgorithm;

// `new GeneticAlgorithm()` (:15-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for GeneticAlgorithm {
    /// Everything it creates (IncreaseMiscAction, GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let (uuid, misc, magic, block) = {
            let card = &g.cards[c];
            (card.uuid, card.misc, card.magic, card.block)
        };
        add_to_bottom(
            g,
            Action::IncreaseMisc(IncreaseMiscAction::new(uuid, misc, magic)),
        );
        let p = Some(Creature::Player);
        let a = GainBlockAction::new(p, p, block);
        add_to_bottom(g, Action::GainBlock(a));
    }

    /// `applyPowers()` (:41-45).
    fn apply_powers(g: &mut Game, c: CardRef) {
        g.cards[c].base_block = g.cards[c].misc;
        abstract_card::apply_powers_base(g, c);
        // initializeDescription: text
    }

    /// `upgrade()` (:48-53).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_magic_number(card, 1);
            abstract_card::upgrade_name(card);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:56-58): the constructor (`new`)
}
