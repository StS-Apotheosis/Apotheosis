//! Java: com/megacrit/cardcrawl/vfx/cardManip/ExhaustCardEffect.java   [FX(deferred)]
//!
//! After 1.0 s the effect calls `c.resetAttributes()` (:39-42); R-FX runs it at its release (the
//! next decision boundary, or the next turn start if that comes first), wherever the card is by
//! then. `fadingOut` is not modelled (DESIGN §2.2).

use crate::cards::{CardRef, abstract_card};
use crate::game::Game;

/// The completion of an `ExhaustCardEffect(c)`.
pub fn complete(g: &mut Game, c: CardRef) {
    abstract_card::reset_attributes(&mut g.cards[c]);
}
