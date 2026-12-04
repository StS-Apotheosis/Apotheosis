//! Java: com/megacrit/cardcrawl/potions/PotionOfCapacity.java

use crate::actions::Action;
use crate::actions::defect::increase_max_orb_action::IncreaseMaxOrbAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `PotionOfCapacity`.
pub struct PotionOfCapacity;

/// The generated id the class registers under (`PotionId::PotionOfCapacity`).
pub const ID: PotionId = PotionId::PotionOfCapacity;

// `new PotionOfCapacity()` (:16-20): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for PotionOfCapacity {
    /// Everything it creates (IncreaseMaxOrbAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:31-35).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        if g.room.phase == RoomPhase::Combat {
            let potency = potions::potency(g, slot);
            add_to_bottom(
                g,
                Action::IncreaseMaxOrb(IncreaseMaxOrbAction::new(potency)),
            );
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:23-28): text and potency (`getPotency`)
    //   getPotency (:38-40): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:43-45): the constructor (`new`)
}
