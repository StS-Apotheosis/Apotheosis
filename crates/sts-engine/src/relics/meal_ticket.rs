//! Java: com/megacrit/cardcrawl/relics/MealTicket.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::rooms::RoomClass;

/// `MealTicket`.
pub struct MealTicket;

/// The generated id the class registers under (`RelicId::MealTicket`).
pub const ID: RelicId = RelicId::MealTicket;

// `new MealTicket()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for MealTicket {
    /// Every override is ported (`justEnteredRoom`, `canSpawn`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `justEnteredRoom(room)` (:22-29): in a ShopRoom (`getCurrRoom()`), a
    /// `RelicAboveCreatureAction` at the top (a cosmetic placeholder, which `addToTop` drops
    /// outside COMBAT, J:actions/GameActionManager.java:132-136) and `player.heal(15)` (the
    /// player's `heal(int)`); the flash is display.
    fn just_entered_room(g: &mut Game, _i: usize) {
        if g.room.class == RoomClass::ShopRoom {
            // flash(): display
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            abstract_player::heal(g, 15);
        }
    }

    /// `canSpawn()` (:32-34): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:37-39): the constructor (`new`)
}
