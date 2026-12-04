//! Java: com/megacrit/cardcrawl/potions/EssenceOfDarkness.java

use crate::actions::Action;
use crate::actions::defect::essence_of_darkness_action::EssenceOfDarknessAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `EssenceOfDarkness`.
pub struct EssenceOfDarkness;

/// The generated id the class registers under (`PotionId::EssenceOfDarkness`).
pub const ID: PotionId = PotionId::EssenceOfDarkness;

// `new EssenceOfDarkness()` (:18-22): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for EssenceOfDarkness {
    /// Everything it creates (EssenceOfDarknessAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:35-40).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // :36 target = AbstractDungeon.player: unused after
        if g.room.phase == RoomPhase::Combat {
            let potency = potions::potency(g, slot);
            add_to_bottom(
                g,
                Action::EssenceOfDarkness(EssenceOfDarknessAction::new(potency)),
            );
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:25-32): text and potency (`getPotency`)
    //   getPotency (:43-45): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:48-50): the constructor (`new`)
}
