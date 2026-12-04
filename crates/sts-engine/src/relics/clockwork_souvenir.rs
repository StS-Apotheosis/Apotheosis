//! Java: com/megacrit/cardcrawl/relics/ClockworkSouvenir.java (M1 plan §5 TS-3; Decision 3:
//! pulled forward from M4 as the only M1 source of Artifact).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::artifact_power;
use crate::relics::RelicClass;

/// `ClockworkSouvenir`.
pub struct ClockworkSouvenir;

/// The generated id the class registers under (`RelicId::ClockworkSouvenir`).
pub const ID: RelicId = RelicId::ClockworkSouvenir;

impl RelicClass for ClockworkSouvenir {
    /// ArtifactPower and ApplyPowerAction's Artifact branch are ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:19-23): `addToTop(ApplyPowerAction(p, p, ArtifactPower(p, 1), 1))`;
    /// `flash()` only sets the relic's `flashTimer` (J:relics/AbstractRelic.java:1226-1228),
    /// which only rendering reads.
    fn at_battle_start(g: &mut Game, _i: usize) {
        let p = artifact_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, 1);
        add_to_top(g, Action::ApplyPower(a));
    }
}
