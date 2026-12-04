//! Java: com/megacrit/cardcrawl/relics/PeacePipe.java

use crate::canonical::fields::NoFields;
use crate::cards::card_group;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::ui::campfire::CampfireOption;

/// `PeacePipe`.
pub struct PeacePipe;

/// The generated id the class registers under (`RelicId::PeacePipe`).
pub const ID: RelicId = RelicId::PeacePipe;

// `new PeacePipe()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for PeacePipe {
    /// Every override is ported (`canSpawn`, `addCampfireOption`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `canSpawn()` (:23-37): false from floor 48 (`!Settings.isEndless`); else fewer than two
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

    /// `addCampfireOption(options)` (:40-42): a `TokeOption`, usable while the master deck has a
    /// purgeable card out of a bottle (`getGroupWithoutBottledCards(getPurgeableCards())`).
    fn add_campfire_option(g: &Game, _i: usize, options: &mut Vec<CampfireOption>) {
        let purgeable = card_group::master_deck_purgeable(g);
        let usable = !card_group::without_bottled_cards(g, &purgeable).is_empty();
        options.push(CampfireOption::toke(usable));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:45-47): the constructor (`new`)
}
