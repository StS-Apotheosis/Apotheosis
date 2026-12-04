//! Java: com/megacrit/cardcrawl/relics/VelvetChoker.java

use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::monsters::MonRef;
use crate::relics::RelicClass;

/// `VelvetChoker`.
pub struct VelvetChoker;

/// The generated id the class registers under (`RelicId::VelvetChoker`).
pub const ID: RelicId = RelicId::VelvetChoker;

/// `PLAY_LIMIT` (:11).
const PLAY_LIMIT: i32 = 6;

// `new VelvetChoker()` (:13-15): `Relic::make_copy` builds the object from the jar dump.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:22-24)

impl RelicClass for VelvetChoker {
    /// It creates nothing; its acquisition hooks are ported (track E).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:45-47).
    fn at_battle_start(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    /// `atTurnStart()` (:50-52): also at battle start (J:rooms/AbstractRoom.java:272).
    fn at_turn_start(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    /// `onPlayCard(card, m)` (:55-62): counts the turn's plays up to the limit.
    fn on_play_card(g: &mut Game, i: usize, _card: CardRef, _m: Option<MonRef>) {
        let r = &mut g.player.relics[i];
        if r.counter < PLAY_LIMIT {
            r.counter += 1;
            // counter >= 6: flash, cosmetic
        }
    }

    /// `canPlay(card)` (:65-72): no card once the limit is reached (`cantUseMessage` is text).
    fn can_play(g: &Game, i: usize, _card: CardRef) -> bool {
        g.player.relics[i].counter < PLAY_LIMIT
    }

    /// `onVictory()` (:75-77).
    fn on_victory(g: &mut Game, i: usize) {
        g.player.relics[i].counter = -1;
    }

    /// `onEquip()` (:35-37): `energy.energyMaster++`. A combat spec obtains its relics without
    /// `onEquip` (`instantObtain(p, slot, false)`, DESIGN §7.8 step 3, on both sides) and sets
    /// `energy_master` itself.
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_add(1);
    }

    /// `onUnequip()` (:40-42): `energy.energyMaster--`.
    fn on_unequip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_sub(1);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   updateDescription (:27-32): text
    //   makeCopy (:80-82): the constructor (`new`)
}
