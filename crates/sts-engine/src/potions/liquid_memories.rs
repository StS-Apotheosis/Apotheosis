//! Java: com/megacrit/cardcrawl/potions/LiquidMemories.java

use crate::actions::Action;
use crate::actions::common::better_discard_pile_to_hand_action::BetterDiscardPileToHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `LiquidMemories`.
pub struct LiquidMemories;

/// The generated id the class registers under (`PotionId::LiquidMemories`).
pub const ID: PotionId = PotionId::LiquidMemories;

// `new LiquidMemories()` (:14-26): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for LiquidMemories {
    /// Everything it creates (BetterDiscardPileToHandAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:42-44).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        // `new BetterDiscardPileToHandAction(potency, 0)`: the cards cost 0 this turn.
        let a = BetterDiscardPileToHandAction::with_cost(potency, 0);
        add_to_bottom(g, Action::BetterDiscardPileToHand(a));
    }

    // Overrides with no logic to port:
    //   initializeData (:29-39): text and potency (`getPotency`)
    //   getPotency (:47-49): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:52-54): the constructor (`new`)
}
