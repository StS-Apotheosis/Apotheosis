//! Java: com/megacrit/cardcrawl/relics/Matryoshka.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::enums::RelicTier;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `Matryoshka`.
pub struct Matryoshka;

/// The generated id the class registers under (`RelicId::Matryoshka`).
pub const ID: RelicId = RelicId::Matryoshka;

// `new Matryoshka()` (:10-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Matryoshka {
    /// Every override is ported (`onChestOpen`, `setCounter`, `canSpawn`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onChestOpen(bossChest)` (:21-39): for a non-boss chest while charged (`counter > 0`):
    /// `counter--`, a `RelicAboveCreatureAction` at the top (a cosmetic placeholder; dropped
    /// outside COMBAT, J:actions/GameActionManager.java:132-136), then a
    /// relic reward of `relicRng.randomBoolean(0.75F)` ? COMMON : UNCOMMON (added before the
    /// chest's own gold and relic, `AbstractChest.open`); spent at 0 (`setCounter(-2)`). The
    /// flash and the descriptions are display and text.
    fn on_chest_open(g: &mut Game, i: usize, boss_chest: bool) {
        if !boss_chest && g.player.relics[i].counter > 0 {
            g.player.relics[i].counter = g.player.relics[i].counter.wrapping_sub(1);
            // flash(): display
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            if rng!(
                g,
                RelicRng.random_boolean_chance(0.75),
                site!("Matryoshka#onChestOpen")
            ) {
                abstract_room::add_relic_to_rewards(g, RelicTier::Common);
            } else {
                abstract_room::add_relic_to_rewards(g, RelicTier::Uncommon);
            }
            if g.player.relics[i].counter == 0 {
                Self::set_counter(g, i, -2);
            }
            // description = DESCRIPTIONS[2] or [1]: text
        }
    }

    /// `setCounter(setCounter)` (:42-48): the counter, then at -2 `usedUp()` (`grayscale`,
    /// `usedUp`; the description and tips are text, J:relics/AbstractRelic.java:140-147) and the
    /// counter at -2 again.
    fn set_counter(g: &mut Game, i: usize, set_counter: i32) {
        let r = &mut g.player.relics[i];
        r.counter = set_counter;
        if set_counter == -2 {
            r.grayscale = true;
            r.used_up = true;
            r.counter = -2;
        }
    }

    /// `canSpawn()` (:51-53): `Settings.isEndless || floorNum <= 40`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 40
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:56-58): the constructor (`new`)
}
