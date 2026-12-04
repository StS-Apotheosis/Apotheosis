//! Java: com/megacrit/cardcrawl/potions/BlockPotion.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `BlockPotion`.
pub struct BlockPotion;

/// The generated id the class registers under (`PotionId::BlockPotion`).
pub const ID: PotionId = PotionId::BlockPotion;

// `new BlockPotion()` (:16-19): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for BlockPotion {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:31-33).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, potency)));
    }

    // Overrides with no logic to port:
    //   initializeData (:22-28): text and potency (`getPotency`)
    //   getPotency (:36-38): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:41-43): the constructor (`new`)
}
