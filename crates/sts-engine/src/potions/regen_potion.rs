//! Java: com/megacrit/cardcrawl/potions/RegenPotion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::powers::regen_power;

/// `RegenPotion`.
pub struct RegenPotion;

/// The generated id the class registers under (`PotionId::RegenPotion`).
pub const ID: PotionId = PotionId::RegenPotion;

// `new RegenPotion()` (:18-21): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for RegenPotion {
    /// Everything it creates (ApplyPowerAction, RegenPower, RegenAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:33-37).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        if g.room.phase == RoomPhase::Combat {
            let potency = potions::potency(g, slot);
            let p = Some(Creature::Player);
            let r = regen_power::new(Creature::Player, potency);
            let a = ApplyPowerAction::new(g, p, p, r, potency);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:24-30): text and potency (`getPotency`)
    //   getPotency (:40-42): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:45-47): the constructor (`new`)
}
