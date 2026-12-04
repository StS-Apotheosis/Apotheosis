//! Java: com/megacrit/cardcrawl/relics/TwistedFunnel.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::poison_power;
use crate::relics::RelicClass;

/// `TwistedFunnel`.
pub struct TwistedFunnel;

/// The generated id the class registers under (`RelicId::TwistedFunnel`).
pub const ID: RelicId = RelicId::TwistedFunnel;

// `new TwistedFunnel()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for TwistedFunnel {
    /// Everything it creates (ApplyPowerAction, PoisonPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:22-30).
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        // :25 an enhanced-for over `getMonsters().monsters`
        let mut mi = 0;
        while let Some(m) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            let c = &g.mons.get(m).c;
            if !c.is_dead && !c.is_dying {
                let mo = Creature::Monster(m);
                let p = poison_power::new(mo, Creature::Player, 4);
                let a = ApplyPowerAction::new(g, Some(mo), Some(Creature::Player), p, 4);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:33-35): the constructor (`new`)
}
