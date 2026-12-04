//! Java: com/megacrit/cardcrawl/potions/Ambrosia.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::{PotionId, StanceId};
use crate::potions::PotionClass;

/// `Ambrosia`.
pub struct Ambrosia;

/// The generated id the class registers under (`PotionId::Ambrosia`).
pub const ID: PotionId = PotionId::Ambrosia;

// `new Ambrosia()` (:18-22): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for Ambrosia {
    /// Everything it creates (ChangeStanceAction, DivinityStance) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:34-38).
    fn use_(g: &mut Game, _slot: usize, _target: Option<Creature>) {
        if g.room.phase == RoomPhase::Combat {
            let a = ChangeStanceAction::new(StanceId::Divinity);
            add_to_bottom(g, Action::ChangeStance(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:25-31): text and potency (`getPotency`)
    //   getPotency (:41-43): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:46-48): the constructor (`new`)
}
