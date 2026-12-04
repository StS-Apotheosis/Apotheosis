//! Java: com/megacrit/cardcrawl/potions/SteroidPotion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::powers::{lose_strength_power, strength_power};

/// `SteroidPotion`.
pub struct SteroidPotion;

/// The generated id the class registers under (`PotionId::SteroidPotion`).
pub const ID: PotionId = PotionId::SteroidPotion;

// `new SteroidPotion()` (:19-22): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for SteroidPotion {
    /// Everything it creates (ApplyPowerAction, StrengthPower, LoseStrengthPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:34-40).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // target = AbstractDungeon.player
        if g.room.phase == RoomPhase::Combat {
            let potency = potions::potency(g, slot);
            let p = Some(Creature::Player);
            let s = strength_power::new(Creature::Player, potency);
            let a = ApplyPowerAction::new(g, p, p, s, potency);
            add_to_bottom(g, Action::ApplyPower(a));
            let l = lose_strength_power::new(Creature::Player, potency);
            let a = ApplyPowerAction::new(g, p, p, l, potency);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:25-31): text and potency (`getPotency`)
    //   getPotency (:43-45): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:48-50): the constructor (`new`)
}
