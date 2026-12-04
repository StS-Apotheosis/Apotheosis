//! Java: com/megacrit/cardcrawl/potions/BloodPotion.java

use crate::actions::Action;
use crate::actions::common::heal_action::HealAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `BloodPotion`.
pub struct BloodPotion;

/// The generated id the class registers under (`PotionId::BloodPotion`).
pub const ID: PotionId = PotionId::BloodPotion;

// `new BloodPotion()` (:17-21): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for BloodPotion {
    /// Everything it creates (HealAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:32-38).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // `(int)(maxHealth * (potency / 100.0F))`: i2f, fdiv, fmul, f2i.
        let amount = (g.player.c.max_hp as f32 * (potions::potency(g, slot) as f32 / 100.0)) as i32;
        if g.room.phase == RoomPhase::Combat {
            let p = Some(Creature::Player);
            add_to_bottom(g, Action::Heal(HealAction::new(p, p, amount)));
        } else {
            // `player.heal(int)`: the player's override (the bloodied re-check).
            abstract_player::heal(g, amount);
        }
    }

    /// `canUse()` (:41-45).
    fn can_use(g: &Game, _slot: usize) -> bool {
        potions::can_use_out_of_combat_too(g)
    }

    // Overrides with no logic to port:
    //   initializeData (:24-29): text and potency (`getPotency`)
    //   getPotency (:48-50): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:53-55): the constructor (`new`)
}
