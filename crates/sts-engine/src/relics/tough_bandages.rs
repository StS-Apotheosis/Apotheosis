//! Java: com/megacrit/cardcrawl/relics/ToughBandages.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `ToughBandages`.
pub struct ToughBandages;

/// The generated id the class registers under (`RelicId::ToughBandages`).
pub const ID: RelicId = RelicId::ToughBandages;

// `new ToughBandages()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for ToughBandages {
    /// Everything it creates (RelicAboveCreatureAction, GainBlockAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onManualDiscard()` (:21-25).
    fn on_manual_discard(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        // :24 the four-argument form, `superFast = true`
        let p = Some(Creature::Player);
        add_to_bottom(
            g,
            Action::GainBlock(GainBlockAction::new_fast(p, p, 3, true)),
        );
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:28-30): the constructor (`new`)
}
