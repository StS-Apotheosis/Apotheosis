//! Java: com/megacrit/cardcrawl/relics/BagOfMarbles.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::vulnerable_power;
use crate::relics::RelicClass;

/// `BagOfMarbles`.
pub struct BagOfMarbles;

/// The generated id the class registers under (`RelicId::BagOfMarbles`).
pub const ID: RelicId = RelicId::BagOfMarbles;

// `new BagOfMarbles()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for BagOfMarbles {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:23-30): an enhanced-for over `room.monsters.monsters` (every monster
    /// of the list, none skipped), each a RelicAbove placeholder then
    /// `ApplyPowerAction(mo, p, VulnerablePower(mo, 1, false), 1, true)` at the bottom
    /// (`isFast` is moot under FAST_MODE: the same 0.1F start).
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        let mut mi = 0;
        while let Some(m) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            let mo = Creature::Monster(m);
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let p = vulnerable_power::new(g, mo, 1, false);
            let a = ApplyPowerAction::new(g, Some(mo), Some(Creature::Player), p, 1);
            add_to_bottom(g, Action::ApplyPower(a));
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:33-35): the constructor (`new`)
}
