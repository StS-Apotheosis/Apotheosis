//! Java: com/megacrit/cardcrawl/potions/ColorlessPotion.java
//!
//! A random generator (`docs/PORTING.md` step 7): drinking it offers three colorless cards
//! (DiscoveryAction's `generateColorlessCardChoices`, `returnTrulyRandomColorlessCardInCombat`).
//! Its `use` was a documented no-op from 2026-10-01 until the colorless cards were ported (M3
//! track X, 2026-10-04: docs/DEVIATIONS.md §7).

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::discovery_action::DiscoveryAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `ColorlessPotion`.
pub struct ColorlessPotion;

/// The generated id the class registers under (`PotionId::ColorlessPotion`).
pub const ID: PotionId = PotionId::ColorlessPotion;

// `new ColorlessPotion()` (:14-17): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for ColorlessPotion {
    /// Everything it creates (DiscoveryAction, the card reward screen, the colorless cards it
    /// offers, whose class the pool draw checks) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:33-35): `addToBot(new DiscoveryAction(true, potency))`, a choice of three
    /// colorless cards and `potency` copies of the chosen one (Sacred Bark doubles it: two
    /// copies).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        let a = DiscoveryAction::new_colorless(true, potency);
        add_to_bottom(g, Action::Discovery(a));
    }

    // Overrides with no logic to port:
    //   initializeData (:20-30): text and potency (`getPotency`)
    //   getPotency (:38-40): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:43-45): the constructor (`new`)
}
