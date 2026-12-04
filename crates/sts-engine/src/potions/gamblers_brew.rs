//! Java: com/megacrit/cardcrawl/potions/GamblersBrew.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::gambling_chip_action::GamblingChipAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::PotionClass;

/// `GamblersBrew`.
pub struct GamblersBrew;

/// The generated id the class registers under (`PotionId::GamblersBrew`).
pub const ID: PotionId = PotionId::GamblersBrew;

// `new GamblersBrew()` (:14-17): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for GamblersBrew {
    /// Everything it creates (GamblingChipAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:27-31).
    fn use_(g: &mut Game, _slot: usize, _target: Option<Creature>) {
        if !g.player.hand.is_empty() {
            let a = GamblingChipAction::new(Some(Creature::Player), true);
            add_to_bottom(g, Action::GamblingChip(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:20-24): text and potency (`getPotency`)
    //   getPotency (:34-36): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:39-41): the constructor (`new`)
}
