//! Java: com/megacrit/cardcrawl/relics/Brimstone.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::strength_power;
use crate::relics::RelicClass;

/// `Brimstone`.
pub struct Brimstone;

/// The generated id the class registers under (`RelicId::Brimstone`).
pub const ID: RelicId = RelicId::Brimstone;

// `new Brimstone()` (:14-16): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for Brimstone {
    /// Everything it creates (RelicAboveCreatureAction, ApplyPowerAction, StrengthPower) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStart()` (:24-32): also at battle start (J:rooms/AbstractRoom.java:272). The
    /// placeholder at the bottom, then the player's Strength 2 at the top, then one Strength 1
    /// per monster at the top: an enhanced-for over `getMonsters().monsters` (every monster of
    /// the list, dead ones too: `ApplyPowerAction.update` skips them), so the last monster's
    /// comes first.
    fn at_turn_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let p = Creature::Player;
        let pw = strength_power::new(p, 2);
        let a = ApplyPowerAction::new(g, Some(p), Some(p), pw, 2);
        add_to_top(g, Action::ApplyPower(a));
        let mut mi = 0;
        while let Some(m) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            let mo = Creature::Monster(m);
            let pw = strength_power::new(mo, 1);
            let a = ApplyPowerAction::new(g, Some(mo), Some(mo), pw, 1);
            add_to_top(g, Action::ApplyPower(a));
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:19-21): text
    //   makeCopy (:35-37): the constructor (`new`)
}
