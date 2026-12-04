//! Java: com/megacrit/cardcrawl/relics/RingOfTheSerpent.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player::has_relic;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `RingOfTheSerpent`.
pub struct RingOfTheSerpent;

/// The generated id the class registers under (`RelicId::RingOfTheSerpent`).
pub const ID: RelicId = RelicId::RingOfTheSerpent;

// `new RingOfTheSerpent()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for RingOfTheSerpent {
    /// A starter swap: the boss relic screen `instantObtain`s it into slot 0 in place of Ring of
    /// the Snake (`screens::boss_relic_select_screen::is_starter_swap`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:19-21).
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.master_hand_size = g.player.master_hand_size.wrapping_add(1);
    }

    /// `onUnequip()` (:24-26).
    fn on_unequip(g: &mut Game, _i: usize) {
        g.player.master_hand_size = g.player.master_hand_size.wrapping_sub(1);
    }

    /// `atTurnStart()` (:29-31).
    fn at_turn_start(_g: &mut Game, _i: usize) {
        // flash: cosmetic
    }

    /// `canSpawn()` (:34-36).
    fn can_spawn(g: &Game) -> bool {
        has_relic(g, RelicId::RingOfTheSnake)
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:39-41): the constructor (`new`)
}
