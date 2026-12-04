//! Java: com/megacrit/cardcrawl/relics/ChampionsBelt.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::weak_power;
use crate::relics::RelicClass;

/// `ChampionsBelt`.
pub struct ChampionsBelt;

/// The generated id the class registers under (`RelicId::ChampionBelt`).
pub const ID: RelicId = RelicId::ChampionBelt;

// `new ChampionsBelt()` (:13-15): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for ChampionsBelt {
    /// `onTrigger(target)` is wired (`ApplyPowerAction.update`, the player applying Vulnerable);
    /// WeakPower is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onTrigger(target)` (:23-26): 1 Weak (`isSourceMonster = false`) on the target, from the
    /// player.
    fn on_trigger_target(g: &mut Game, _i: usize, target: Creature) {
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let w = weak_power::new(target, 1, false);
        let a = ApplyPowerAction::new(g, Some(target), Some(Creature::Player), w, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:29-31): the constructor (`new`)
}
