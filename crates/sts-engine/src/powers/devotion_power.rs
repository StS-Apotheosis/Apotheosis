//! Java: com/megacrit/cardcrawl/powers/watcher/DevotionPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::canonical::fields::NoFields;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::{PowerId, StanceId};
use crate::powers::{Power, PowerClass, PowerRef, mantra_power};

/// `DevotionPower`.
pub struct DevotionPower;

/// The generated id the class registers under (`PowerId::DevotionPower`).
pub const ID: PowerId = PowerId::DevotionPower;

/// `new DevotionPower(owner, newAmount)` (:15-22).
pub fn new(owner: Creature, new_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = new_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for DevotionPower {
    /// Everything it creates (ChangeStanceAction, ApplyPowerAction, MantraPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurnPostDraw()` (:30-37).
    fn at_start_of_turn_post_draw(g: &mut Game, p: PowerRef) {
        // flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        if !has_power(g, Creature::Player, PowerId::Mantra) && amount >= 10 {
            let a = ChangeStanceAction::new(StanceId::Divinity);
            add_to_bottom(g, Action::ChangeStance(a));
        } else {
            let power = mantra_power::new(g, owner, amount);
            let a = ApplyPowerAction::new(g, Some(owner), Some(owner), power, amount);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-27): text
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/watcher/DevotionPower.java:30-37): with ten or more Devotion and no
    //! Mantra the power queues the change to Divinity (:32-33); otherwise Mantra (:35).

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        g
    }

    fn queued(amount: i32, mantra: bool) -> Action {
        let mut g = game();
        let r = g.powers.alloc(new(Creature::Player, amount));
        g.player.c.powers.push(r);
        if mantra {
            let mp = mantra_power::new(&mut g, Creature::Player, 1);
            let m = g.powers.alloc(mp);
            g.player.c.powers.push(m);
        }
        <DevotionPower as PowerClass>::at_start_of_turn_post_draw(&mut g, r);
        assert_eq!(g.am.actions.len(), 1);
        g.am.actions.pop_back().unwrap()
    }

    #[test]
    fn ten_without_mantra_enters_divinity_else_mantra() {
        assert!(matches!(queued(10, false), Action::ChangeStance(_)));
        assert!(matches!(queued(9, false), Action::ApplyPower(_)));
        assert!(matches!(queued(10, true), Action::ApplyPower(_)));
    }
}
