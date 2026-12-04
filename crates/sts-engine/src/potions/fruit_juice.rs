//! Java: com/megacrit/cardcrawl/potions/FruitJuice.java

use crate::canonical::fields::NoFields;
use crate::creature;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `FruitJuice`.
pub struct FruitJuice;

/// The generated id the class registers under (`PotionId::FruitJuice`).
pub const ID: PotionId = PotionId::FruitJuice;

// `new FruitJuice()` (:15-18): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for FruitJuice {
    /// Ported in full (`increaseMaxHp` is `creature::increase_max_hp`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:29-31).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        creature::increase_max_hp(g, Creature::Player, potency, true);
    }

    /// `canUse()` (:34-38).
    fn can_use(g: &Game, _slot: usize) -> bool {
        potions::can_use_out_of_combat_too(g)
    }

    // Overrides with no logic to port:
    //   initializeData (:21-26): text and potency (`getPotency`)
    //   getPotency (:41-43): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:46-48): the constructor (`new`)
}
