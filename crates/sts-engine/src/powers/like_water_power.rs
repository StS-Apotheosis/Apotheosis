//! Java: com/megacrit/cardcrawl/powers/watcher/LikeWaterPower.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{PowerId, StanceId};
use crate::powers::{Power, PowerClass, PowerRef};

/// `LikeWaterPower`.
pub struct LikeWaterPower;

/// The generated id the class registers under (`PowerId::LikeWaterPower`).
pub const ID: PowerId = PowerId::LikeWaterPower;

/// `new LikeWaterPower(owner, amt)` (:14-21).
pub fn new(owner: Creature, amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for LikeWaterPower {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:24-32).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // fontScale: cosmetic
        g.powers[p].amount += amount;
        if g.powers[p].amount > 999 {
            g.powers[p].amount = 999;
        }
    }

    /// `atEndOfTurnPreEndTurnCards(isPlayer)` (:40-48).
    fn at_end_of_turn_pre_end_turn_cards(g: &mut Game, p: PowerRef, is_player: bool) {
        if is_player && g.player.stance.id() == StanceId::Calm {
            // flash: cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let a = GainBlockAction::new(Some(owner), Some(owner), amount);
            add_to_bottom(g, Action::GainBlock(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:35-37): text
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/watcher/LikeWaterPower.java:24-32, :40-48): `stackPower` caps the
    //! amount at 999 (:27); the block comes only for the player's end of turn in Calm (:41-43).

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
    use crate::characters::abstract_player::PlayerStance;

    #[test]
    fn stack_power_caps_at_999() {
        let mut g = game();
        let r = g.powers.alloc(new(Creature::Player, 990));
        g.player.c.powers.push(r);
        <LikeWaterPower as PowerClass>::stack_power(&mut g, r, 5);
        assert_eq!(g.powers[r].amount, 995);
        <LikeWaterPower as PowerClass>::stack_power(&mut g, r, 20);
        assert_eq!(g.powers[r].amount, 999);
    }

    #[test]
    fn block_only_in_calm_and_only_for_the_player() {
        let mut g = game();
        let r = g.powers.alloc(new(Creature::Player, 5));
        g.player.c.powers.push(r);
        <LikeWaterPower as PowerClass>::at_end_of_turn_pre_end_turn_cards(&mut g, r, true);
        assert!(g.am.actions.is_empty(), "Neutral: no block");
        g.player.stance = PlayerStance::of(crate::stances::new(StanceId::Calm));
        <LikeWaterPower as PowerClass>::at_end_of_turn_pre_end_turn_cards(&mut g, r, false);
        assert!(g.am.actions.is_empty(), "not the player's end of turn");
        <LikeWaterPower as PowerClass>::at_end_of_turn_pre_end_turn_cards(&mut g, r, true);
        assert!(matches!(g.am.actions.back(), Some(Action::GainBlock(_))));
        assert_eq!(g.am.actions.len(), 1);
    }
}
