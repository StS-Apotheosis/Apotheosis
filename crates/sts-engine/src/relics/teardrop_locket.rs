//! Java: com/megacrit/cardcrawl/relics/TeardropLocket.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::{RelicId, StanceId};
use crate::relics::RelicClass;

/// `TeardropLocket`.
pub struct TeardropLocket;

/// The generated id the class registers under (`RelicId::TeardropLocket`).
pub const ID: RelicId = RelicId::TeardropLocket;

// `new TeardropLocket()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for TeardropLocket {
    /// Everything it creates (ChangeStanceAction, CalmStance, RelicAboveCreatureAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:20-24).
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash(): cosmetic
        let a = ChangeStanceAction::new(StanceId::Calm);
        add_to_top(g, Action::ChangeStance(a));
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:27-29): the constructor (`new`)
}
