//! Java: com/megacrit/cardcrawl/vfx/FastCardObtainEffect.java   [FX(immediate)]
//!
//! The card obtain of a card reward pick (`CardRewardScreen.acquireCard`, J:screens/
//! CardRewardScreen.java:274-278), a shop purchase and a grid pick: `duration = 0.01F`, so its
//! first `update()` at any tick completes it (DESIGN §4.7, IMMEDIATE): every relic's
//! `onObtainCard`, `souls.obtain(card, true)` (the master deck), every relic's
//! `onMasterDeckChange`. The constructor negates a curse under Omamori (the effect is then
//! created done, still added to its list, and its first visit drops it without completing) and
//! records the obtain (`CardHelper.obtain`: metrics). The card's position, `card.update()`,
//! `shrink()` and the sound are display.

use crate::cards::CardRef;
use crate::game::Game;
use crate::vfx::{self, Effect};

/// `new FastCardObtainEffect(card, x, y)` (:15-28): the effect to add to a list, done when
/// Omamori negated the curse (:16-20; the constructor runs on, :22-27, and `update()` does
/// nothing once `isDone`, :32).
pub fn new(g: &mut Game, card: CardRef) -> Effect {
    let done = vfx::obtain_effect_ctor(g, card);
    Effect::FastCardObtain { card, done }
}

/// The completion (`update()` once `duration < 0`, :28-46).
pub fn complete(g: &mut Game, card: CardRef) {
    vfx::obtain_effect_completion(g, card);
}
