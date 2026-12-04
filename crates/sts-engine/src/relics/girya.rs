//! Java: com/megacrit/cardcrawl/relics/Girya.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::strength_power;
use crate::relics::RelicClass;
use crate::ui::campfire::CampfireOption;

/// `Girya`.
pub struct Girya;

/// The generated id the class registers under (`RelicId::Girya`).
pub const ID: RelicId = RelicId::Girya;

// `new Girya()` (:16-19): `Relic::make_copy` builds the object from the jar dump (its
// `counter = 0` is the dump's counter).

impl RelicClass for Girya {
    /// Ported in full, its rest-site option and `canSpawn` too.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:27-35): Strength equal to the counter (the times lifted; any
    /// non-zero value, as a spec may set it), then a placeholder above it, both at the top.
    fn at_battle_start(g: &mut Game, i: usize) {
        let counter = g.player.relics[i].counter;
        if counter != 0 {
            // flash: cosmetic
            let p = Creature::Player;
            let pw = strength_power::new(p, counter);
            let a = ApplyPowerAction::new(g, Some(p), Some(p), pw, counter);
            add_to_top(g, Action::ApplyPower(a));
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        }
    }

    /// `canSpawn()` (:38-52): false from floor 48 (`!Settings.isEndless`); else fewer than two
    /// of Peace Pipe, Shovel and Girya held (`instanceof` on each relic).
    fn can_spawn(g: &Game) -> bool {
        if g.floor_num >= 48 {
            return false;
        }
        let campfire_relic_count = g
            .player
            .relics
            .iter()
            .filter(|r| matches!(r.id, RelicId::PeacePipe | RelicId::Shovel | RelicId::Girya))
            .count();
        campfire_relic_count < 2
    }

    /// `addCampfireOption(options)` (:55-57): a `LiftOption`, usable while fewer than three lifts
    /// were made (`counter < 3`).
    fn add_campfire_option(g: &Game, i: usize, options: &mut Vec<CampfireOption>) {
        options.push(CampfireOption::lift(g.player.relics[i].counter < 3));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:22-24): text
    //   makeCopy (:60-62): the constructor (`new`)
}
