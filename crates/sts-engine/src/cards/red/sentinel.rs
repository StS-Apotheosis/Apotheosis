//! Java: com/megacrit/cardcrawl/cards/red/Sentinel.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Sentinel`.
pub struct Sentinel;

/// The generated id the class registers under (`CardId::Sentinel`).
pub const ID: CardId = CardId::Sentinel;

// `new Sentinel()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Sentinel {
    /// Everything it creates (GainBlockAction, GainEnergyAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let block = g.cards[c].block;
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
    }

    /// `triggerOnExhaust()` (:36-42): 3 energy if upgraded, else 2, on top of the queue.
    fn trigger_on_exhaust(g: &mut Game, c: CardRef) {
        let amount = if g.cards[c].upgraded { 3 } else { 2 };
        add_to_top(g, Action::GainEnergy(GainEnergyAction::new(amount)));
    }

    /// `upgrade()` (:45-52). The description lines are text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
