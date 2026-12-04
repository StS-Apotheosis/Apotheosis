//! Java: com/megacrit/cardcrawl/powers/watcher/RushdownPower.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `RushdownPower`.
pub struct RushdownPower;

/// The generated id the class registers under (`PowerId::Adaptation`).
pub const ID: PowerId = PowerId::Adaptation;

/// `new RushdownPower(owner, amount)` (:14-21).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for RushdownPower {
    /// Everything it creates (DrawCardAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onChangeStance(oldStance, newStance)` (:33-38).
    fn on_change_stance(
        g: &mut Game,
        p: PowerRef,
        old_stance: crate::generated::ids::StanceId,
        new_stance: crate::generated::ids::StanceId,
    ) {
        if old_stance != new_stance && new_stance == crate::generated::ids::StanceId::Wrath {
            // flash: cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let a = DrawCardAction::new(g, Some(owner), amount, false);
            add_to_bottom(g, Action::DrawCard(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:24-30): text
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/watcher/RushdownPower.java:33-38): a change of stance into Wrath
    //! queues a draw of `amount` cards (:34-36); no other change does.

    use super::*;
    use crate::generated::ids::{EncounterId, StanceId};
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

    #[test]
    fn draws_only_when_entering_wrath() {
        let mut g = game();
        let r = g.powers.alloc(new(Creature::Player, 2));
        g.player.c.powers.push(r);
        let go = |g: &mut Game, a, b| {
            <RushdownPower as PowerClass>::on_change_stance(g, r, a, b);
            g.am.actions.len()
        };
        assert_eq!(go(&mut g, StanceId::Wrath, StanceId::Wrath), 0);
        assert_eq!(go(&mut g, StanceId::Neutral, StanceId::Calm), 0);
        assert_eq!(go(&mut g, StanceId::Wrath, StanceId::Neutral), 0);
        assert_eq!(go(&mut g, StanceId::Calm, StanceId::Wrath), 1);
        assert!(matches!(g.am.actions.back(), Some(Action::DrawCard(_))));
    }
}
