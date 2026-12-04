//! Java: com/megacrit/cardcrawl/vfx/ObtainPotionEffect.java   [FX(immediate)]
//!
//! Entropic Brew's out-of-combat potions (J:potions/EntropicBrew.java:43-46, the effect's one
//! creator, DESIGN V25): the constructor stores the potion (:10-12); the first `update()`
//! (:14-21) obtains it unless Sozu is held and is done, so it completes at its first effects-stage
//! visit (DESIGN §4.7, IMMEDIATE). Rendering and disposal are empty.

use crate::characters::abstract_player::{self, has_relic};
use crate::game::Game;
use crate::generated::ids::{PotionId, RelicId};
use crate::potions;
use crate::vfx::Effect;

/// `new ObtainPotionEffect(potion)` (:10-12). The potion object is a new one
/// (`returnRandomPotion()`'s `PotionHelper.getPotion`), whose fields are its class's
/// initialisers (`potions::new`), so the effect holds its class.
pub fn new(potion: PotionId) -> Effect {
    Effect::ObtainPotion { potion }
}

/// `update()` (:14-21): `player.obtainPotion(potion)` unless Sozu (a full belt drops it, as
/// `obtainPotion` does), then `isDone = true`.
pub fn complete(g: &mut Game, potion: PotionId) {
    if !has_relic(g, RelicId::Sozu) {
        abstract_player::obtain_potion(g, potions::new(potion));
    }
}
