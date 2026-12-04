//! Java: com/megacrit/cardcrawl/potions/DistilledChaosPotion.java

use crate::actions::Action;
use crate::actions::common::play_top_card_action::PlayTopCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::monsters::monster_group;
use crate::potions::{self, PotionClass};

/// `DistilledChaosPotion`.
pub struct DistilledChaosPotion;

/// The generated id the class registers under (`PotionId::DistilledChaos`).
pub const ID: PotionId = PotionId::DistilledChaos;

// `new DistilledChaosPotion()` (:15-27): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for DistilledChaosPotion {
    /// Everything it creates (PlayTopCardAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:38-42).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        for _ in 0..potency {
            // `room.monsters.getRandomMonster(null, true, cardRandomRng)`: drawn now, at use.
            let m = monster_group::get_random_monster_card_random(g, None, true);
            let a = PlayTopCardAction::new(m.map(Creature::Monster), false);
            add_to_bottom(g, Action::PlayTopCard(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:30-35): text and potency (`getPotency`)
    //   getPotency (:45-47): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:50-52): the constructor (`new`)
}
