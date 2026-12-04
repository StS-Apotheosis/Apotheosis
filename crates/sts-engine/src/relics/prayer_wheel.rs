//! Java: com/megacrit/cardcrawl/relics/PrayerWheel.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `PrayerWheel`.
pub struct PrayerWheel;

/// The generated id the class registers under (`RelicId::PrayerWheel`).
pub const ID: RelicId = RelicId::PrayerWheel;

// `new PrayerWheel()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for PrayerWheel {
    /// Every override is ported (`canSpawn`); its effect is `hasRelic("Prayer Wheel")` in
    /// `CombatRewardScreen.setupItemReward` (track C).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `canSpawn()` (:24-26): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:19-21): the constructor (`new`)
}
