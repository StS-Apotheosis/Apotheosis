//! Java: com/megacrit/cardcrawl/potions/EssenceOfSteel.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::powers::plated_armor_power;

/// `EssenceOfSteel`.
pub struct EssenceOfSteel;

/// The generated id the class registers under (`PotionId::EssenceOfSteel`).
pub const ID: PotionId = PotionId::EssenceOfSteel;

// `new EssenceOfSteel()` (:17-29): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for EssenceOfSteel {
    /// Everything it creates (ApplyPowerAction, PlatedArmorPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:40-45).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // target = AbstractDungeon.player
        if g.room.phase == RoomPhase::Combat {
            let potency = potions::potency(g, slot);
            let p = Some(Creature::Player);
            let pa = plated_armor_power::new(Creature::Player, potency);
            let a = ApplyPowerAction::new(g, p, p, pa, potency);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:32-37): text and potency (`getPotency`)
    //   getPotency (:48-50): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:53-55): the constructor (`new`)
}
