//! Java: com/megacrit/cardcrawl/relics/Shovel.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::ui::campfire::CampfireOption;

/// `Shovel`.
pub struct Shovel;

/// The generated id the class registers under (`RelicId::Shovel`).
pub const ID: RelicId = RelicId::Shovel;

// `new Shovel()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Shovel {
    /// Every override is ported (`canSpawn`, `addCampfireOption`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `canSpawn()` (:22-36): false from floor 48 (`!Settings.isEndless`); else fewer than two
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

    /// `addCampfireOption(options)` (:39-41): a `DigOption` (always usable).
    fn add_campfire_option(_g: &Game, _i: usize, options: &mut Vec<CampfireOption>) {
        options.push(CampfireOption::dig());
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:44-46): the constructor (`new`)
}
