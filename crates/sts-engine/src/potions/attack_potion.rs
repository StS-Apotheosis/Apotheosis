//! Java: com/megacrit/cardcrawl/potions/AttackPotion.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::discovery_action::DiscoveryAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `AttackPotion`.
pub struct AttackPotion;

/// The generated id the class registers under (`PotionId::AttackPotion`).
pub const ID: PotionId = PotionId::AttackPotion;

// `new AttackPotion()` (:15-18): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for AttackPotion {
    /// Everything it creates (DiscoveryAction, the card reward screen) is ported. A random
    /// generator (`docs/PORTING.md` step 7): its cards come from the combat pools
    /// (`abstract_dungeon::return_truly_random_card_in_combat`), so it is quarantined
    /// (`presets::QUARANTINE_POTIONS`) until every card it can draw is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:34-36): a choice of three attacks, `potency` copies of the chosen one
    /// (Sacred Bark doubles it: two copies).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        let a = DiscoveryAction::new_typed(CardType::Attack, potency);
        add_to_bottom(g, Action::Discovery(a));
    }

    // Overrides with no logic to port:
    //   initializeData (:21-31): text and potency (`getPotency`)
    //   getPotency (:39-41): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:44-46): the constructor (`new`)
}
