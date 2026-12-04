//! Java: com/megacrit/cardcrawl/relics/MeatOnTheBone.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `MeatOnTheBone`.
pub struct MeatOnTheBone;

/// The generated id the class registers under (`RelicId::MeatOnTheBone`).
pub const ID: RelicId = RelicId::MeatOnTheBone;

/// `HEAL_AMT` = 12 (:10). The code uses the literal.
const HEAL_AMT: i32 = 12;

// `new MeatOnTheBone()` (:12-14): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for MeatOnTheBone {
    /// `onTrigger` is wired (`AbstractRoom.endBattle`); `onBloodied`/`onNotBloodied` only drive
    /// the `pulse` glow, which only rendering reads for this relic.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onBloodied()` (:33-36): `flash()` and `pulse = true`, both display only (`pulse` feeds
    /// `updateFlash`, J:relics/AbstractRelic.java:474-484; not dumped, canonical_state.md §9.3).
    fn on_bloodied(_g: &mut Game, _i: usize) {}

    /// `onNotBloodied()` (:39-41): `stopPulse()`, display only.
    fn on_not_bloodied(_g: &mut Game, _i: usize) {}

    /// `onTrigger()` (:22-30): at the end of a won combat, heals 12 when at or below half HP.
    /// The test is a float compare (`currentHealth <= maxHealth / 2.0F`).
    fn on_trigger(g: &mut Game, _i: usize) {
        let (hp, max_hp) = (g.player.c.hp, g.player.c.max_hp);
        if (hp as f32) <= (max_hp as f32) / 2.0 && hp > 0 {
            // flash: cosmetic
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            // p.heal(12): AbstractPlayer.heal(int) (J:characters/AbstractPlayer.java:1775-1784)
            abstract_player::heal(g, HEAL_AMT);
            // stopPulse: display only
        }
    }

    /// `canSpawn()` (:44-46): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:49-51): the constructor (`new`)
}
