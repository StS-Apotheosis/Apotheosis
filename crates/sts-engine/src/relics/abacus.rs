//! Java: com/megacrit/cardcrawl/relics/Abacus.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Abacus`.
pub struct Abacus;

/// The generated id the class registers under (`RelicId::TheAbacus`).
pub const ID: RelicId = RelicId::TheAbacus;

// `new Abacus()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Abacus {
    /// Ported in full (M2 R1b).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onShuffle()` (:21-25): a RelicAbove placeholder, then 6 block, at the bottom.
    fn on_shuffle(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), 6);
        add_to_bottom(g, Action::GainBlock(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:28-30): the constructor (`new`)
}
