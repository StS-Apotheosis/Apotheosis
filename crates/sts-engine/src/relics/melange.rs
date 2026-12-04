//! Java: com/megacrit/cardcrawl/relics/Melange.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::scry_action::{ScryAction, ScryOpener};
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Melange`.
pub struct Melange;

/// The generated id the class registers under (`RelicId::Melange`).
pub const ID: RelicId = RelicId::Melange;

// `new Melange()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Melange {
    /// Everything it creates (ScryAction, core) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onShuffle()` (:20-24).
    fn on_shuffle(g: &mut Game, _i: usize) {
        // :21 flash(): cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        // :23 (marked as this hook's: not Java, `ScryOpener`)
        let a = ScryAction::new(g, 3).opened_by(ScryOpener::Melange);
        add_to_bottom(g, Action::Scry(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:27-29): the constructor (`new`)
}
