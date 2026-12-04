//! Java: com/megacrit/cardcrawl/cards/red/GhostlyArmor.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::actions::utility::exhaust_all_ethereal_action::ExhaustAllEtherealAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `GhostlyArmor`.
pub struct GhostlyArmor;

/// The generated id the class registers under (`CardId::GhostlyArmor`).
pub const ID: CardId = CardId::GhostlyArmor;

// `new GhostlyArmor()` (:15-29): the constructor's values (ethereal) come from the jar dump
// (`CardDef`).

impl CardClass for GhostlyArmor {
    /// Ported in full (M2 T1b).
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
    }

    /// `triggerOnEndOfPlayerTurn()` (:37-39): replaces the base body (no `super` call), so the
    /// card itself is exhausted by the `ExhaustAllEtherealAction`, with every other ethereal card
    /// still in hand when it runs.
    fn trigger_on_end_of_player_turn(g: &mut Game, _c: CardRef) {
        add_to_top(
            g,
            Action::ExhaustAllEthereal(ExhaustAllEtherealAction::new()),
        );
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
