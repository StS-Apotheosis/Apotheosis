//! Java: com/megacrit/cardcrawl/vfx/cardManip/ShowCardAndObtainEffect.java   [FX(deferred)]
//!
//! The card obtain of the events, Neow and Match and Keep: after 0.5 s under FAST_MODE (:34-38)
//! the completion (:91-104) runs every relic's `onObtainCard`, `souls.obtain(card, true)` (the
//! master deck) and every relic's `onMasterDeckChange`, which R-FX runs at the next decision
//! boundary (DESIGN §4.7). The constructor negates a curse under Omamori (the effect is created
//! done, still added to its list by the caller, and dropped at its list's next visit without
//! completing; a decision reached before that visit dumps it) and records the obtain
//! (`CardHelper.obtain`: metrics; `UnlockTracker.markCardAsSeen`: profile).
//! `identifySpawnLocation` (:51-86: the card's target position, with unseeded `MathUtils.random`
//! past the fifth pending effect), the `CardPoofEffect` and the draw scales are display.

use crate::cards::CardRef;
use crate::game::Game;
use crate::vfx::{self, Effect};

/// `new ShowCardAndObtainEffect(card, x, y)` (:46-48): `convergeCards = true`.
pub fn new(g: &mut Game, card: CardRef) -> Effect {
    with_converge(g, card, true)
}

/// `new ShowCardAndObtainEffect(card, x, y, convergeCards)` (:23-44): the effect to add to a
/// list, done when Omamori negated the curse (:24-29). `converge = convergeCards` is written on
/// that path alone (javap: the one `putfield converge` sits in the branch, which falls through
/// to the rest of the constructor), so an effect that is not done keeps the default false.
pub fn with_converge(g: &mut Game, card: CardRef, converge_cards: bool) -> Effect {
    let done = vfx::obtain_effect_ctor(g, card);
    Effect::ShowCardAndObtain {
        card,
        converge: done && converge_cards,
        done,
    }
}

/// The completion (`update()` once `duration < 0`, :88-105).
pub fn complete(g: &mut Game, card: CardRef) {
    vfx::obtain_effect_completion(g, card);
}
