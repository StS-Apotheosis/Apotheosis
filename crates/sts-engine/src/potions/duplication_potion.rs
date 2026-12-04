//! Java: com/megacrit/cardcrawl/potions/DuplicationPotion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::powers::duplication_power;

/// `DuplicationPotion`.
pub struct DuplicationPotion;

/// The generated id the class registers under (`PotionId::DuplicationPotion`).
pub const ID: PotionId = PotionId::DuplicationPotion;

// `new DuplicationPotion()` (:17-29): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for DuplicationPotion {
    /// Everything it creates (ApplyPowerAction, DuplicationPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:45-51).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        if g.room.phase == RoomPhase::Combat {
            let potency = potions::potency(g, slot);
            let p = Some(Creature::Player);
            let d = duplication_power::new(Creature::Player, potency);
            let a = ApplyPowerAction::new(g, p, p, d, potency);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:32-42): text and potency (`getPotency`)
    //   getPotency (:54-56): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:59-61): the constructor (`new`)
}
