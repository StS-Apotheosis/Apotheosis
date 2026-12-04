//! Java: com/megacrit/cardcrawl/relics/ToyOrnithopter.java

use crate::actions::Action;
use crate::actions::common::heal_action::HealAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `ToyOrnithopter`.
pub struct ToyOrnithopter;

/// The generated id the class registers under (`RelicId::ToyOrnithopter`).
pub const ID: RelicId = RelicId::ToyOrnithopter;

// `new ToyOrnithopter()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for ToyOrnithopter {
    /// Everything it creates (the RelicAboveCreatureAction placeholder, HealAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUsePotion()` (:22-30): heal 5, queued in combat.
    fn on_use_potion(g: &mut Game, _i: usize) {
        // flash: cosmetic
        if g.room.phase == RoomPhase::Combat {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let p = Some(Creature::Player);
            add_to_bottom(g, Action::Heal(HealAction::new(p, p, 5)));
        } else {
            // `player.heal(5)`: the player's override.
            abstract_player::heal(g, 5);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:33-35): the constructor (`new`)
}
