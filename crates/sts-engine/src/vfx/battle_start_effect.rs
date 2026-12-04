//! Java: com/megacrit/cardcrawl/vfx/combat/BattleStartEffect.java   [FX(deferred)]
//!
//! Its only logic is `AbstractDungeon.getMonsters().showIntent()` once `duration < 3` and
//! `timer1` has run out (:121-137); R-FX runs it at the combat's first decision boundary
//! (DESIGN §4.7, "Turn-1 intents"). Health bars, sounds and the banner are display.

use crate::game::Game;
use crate::monsters::monster_group;

/// The completion of a `BattleStartEffect`.
pub fn complete(g: &mut Game) {
    monster_group::show_intent(g);
}
