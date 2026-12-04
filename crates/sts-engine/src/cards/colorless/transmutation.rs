//! Java: com/megacrit/cardcrawl/cards/colorless/Transmutation.java
//!
//! An X-cost card (WhirlwindAction's pattern, `TransmutationAction`'s docs) and a random
//! generator (`docs/PORTING.md` step 7): the colorless cards it makes come from the colorless pool.

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::transmutation_action::TransmutationAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Transmutation`.
pub struct Transmutation;

/// The generated id the class registers under (`CardId::Transmutation`).
pub const ID: CardId = CardId::Transmutation;

// `new Transmutation()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Transmutation {
    /// Ported in full (M3 track X): everything it creates (TransmutationAction, its
    /// MakeTempCardInHandActions and the drawn colorless cards, whose class the pool draw checks)
    /// is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-37): `energyOnUse` raised to `EnergyPanel.totalCount` if below it, then
    /// `TransmutationAction(p, upgraded, freeToPlayOnce, energyOnUse)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        if g.cards[c].energy_on_use < g.player.energy {
            g.cards[c].energy_on_use = g.player.energy;
        }
        let card = &g.cards[c];
        let a = TransmutationAction::new(card.upgraded, card.free_to_play_once, card.energy_on_use);
        add_to_bottom(g, Action::Transmutation(a));
    }

    /// `upgrade()` (:45-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:40-42): the constructor (`new`)
}
