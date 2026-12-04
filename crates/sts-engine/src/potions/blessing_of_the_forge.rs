//! Java: com/megacrit/cardcrawl/potions/BlessingOfTheForge.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::armaments_action::ArmamentsAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::PotionClass;

/// `BlessingOfTheForge`.
pub struct BlessingOfTheForge;

/// The generated id the class registers under (`PotionId::BlessingOfTheForge`).
pub const ID: PotionId = PotionId::BlessingOfTheForge;

// `new BlessingOfTheForge()` (:17-20): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for BlessingOfTheForge {
    /// Everything it creates (ArmamentsAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:32-36).
    fn use_(g: &mut Game, _slot: usize, _target: Option<Creature>) {
        if g.room.phase == RoomPhase::Combat {
            // Armaments+'s action: every upgradable hand card, no select.
            add_to_bottom(g, Action::Armaments(ArmamentsAction::new(true)));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:23-29): text and potency (`getPotency`)
    //   getPotency (:39-41): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:44-46): the constructor (`new`)
}
