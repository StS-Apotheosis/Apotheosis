//! Java: com/megacrit/cardcrawl/potions/EnergyPotion.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `EnergyPotion`.
pub struct EnergyPotion;

/// The generated id the class registers under (`PotionId::EnergyPotion`).
pub const ID: PotionId = PotionId::EnergyPotion;

// `new EnergyPotion()` (:13-16): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for EnergyPotion {
    /// Everything it creates (GainEnergyAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:27-29).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(potency)));
    }

    // Overrides with no logic to port:
    //   initializeData (:19-24): text and potency (`getPotency`)
    //   getPotency (:32-34): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:37-39): the constructor (`new`)
}
