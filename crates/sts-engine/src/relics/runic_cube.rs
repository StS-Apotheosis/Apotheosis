//! Java: com/megacrit/cardcrawl/relics/RunicCube.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `RunicCube`.
pub struct RunicCube;

/// The generated id the class registers under (`RelicId::RunicCube`).
pub const ID: RelicId = RelicId::RunicCube;

// `new RunicCube()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for RunicCube {
    /// Ported in full (M2 R1b).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `wasHPLost(damageAmount)` (:22-28): any HP loss in combat queues `DrawCardAction(p, 1)`
    /// on top, then a RelicAbove placeholder above it.
    fn was_hp_lost(g: &mut Game, _i: usize, d: i32) {
        if g.room.phase == RoomPhase::Combat && d > 0 {
            // flash: cosmetic
            let a = DrawCardAction::new(g, Some(Creature::Player), 1, false);
            add_to_top(g, Action::DrawCard(a));
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:31-33): the constructor (`new`)
}
