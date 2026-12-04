//! Java: com/megacrit/cardcrawl/relics/RunicDome.java
//!
//! Its effect is display only in the game: the monsters' intents are not drawn
//! (`hasRelic("Runic Dome")` in `AbstractMonster.render` and `renderTip`,
//! J:monsters/AbstractMonster.java:255, 786). No logic reads it; the env hides the intents in
//! the observation (`sts-env` `view.rs` `displayed_intent`).

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `RunicDome`.
pub struct RunicDome;

/// The generated id the class registers under (`RelicId::RunicDome`).
pub const ID: RelicId = RelicId::RunicDome;

// `new RunicDome()` (:10-12): `Relic::make_copy` builds the object from the jar dump.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:19-21)

impl RelicClass for RunicDome {
    /// It has no logic in combat; its out-of-combat hooks are ported (track E).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:32-34): `energy.energyMaster++`. A combat spec obtains its relics without
    /// `onEquip` (`instantObtain(p, slot, false)`, DESIGN §7.8 step 3, on both sides) and sets
    /// `energy_master` itself.
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_add(1);
    }

    /// `onUnequip()` (:37-39): `energy.energyMaster--`.
    fn on_unequip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_sub(1);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   updateDescription (:24-29): text
    //   makeCopy (:42-44): the constructor (`new`)
}
