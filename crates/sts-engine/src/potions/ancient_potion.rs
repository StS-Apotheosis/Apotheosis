//! Java: com/megacrit/cardcrawl/potions/AncientPotion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::powers::artifact_power;

/// `AncientPotion`.
pub struct AncientPotion;

/// The generated id the class registers under (`PotionId::AncientPotion`).
pub const ID: PotionId = PotionId::AncientPotion;

// `new AncientPotion()` (:18-21): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for AncientPotion {
    /// Everything it creates (ApplyPowerAction, ArtifactPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:33-38).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // target = AbstractDungeon.player
        if g.room.phase == RoomPhase::Combat {
            let potency = potions::potency(g, slot);
            let p = Some(Creature::Player);
            let art = artifact_power::new(Creature::Player, potency);
            let a = ApplyPowerAction::new(g, p, p, art, potency);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:24-30): text and potency (`getPotency`)
    //   getPotency (:41-43): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:46-48): the constructor (`new`)
}
