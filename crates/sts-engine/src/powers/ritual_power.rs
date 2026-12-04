//! Java: com/megacrit/cardcrawl/powers/RitualPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef, strength_power};

/// `RitualPower`.
pub struct RitualPower;

/// The generated id the class registers under (`PowerId::Ritual`).
pub const ID: PowerId = PowerId::Ritual;

crate::java_fields! {
    /// J:powers/RitualPower.java:13-14
    pub struct Fields {
        skip_first: bool = "skipFirst",
        on_player: bool = "onPlayer",
    }
}

/// `new RitualPower(owner, strAmt, playerControlled)` (:15-23).
pub fn new(owner: Creature, str_amt: i32, player_controlled: bool) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = str_amt;
    p.data = PowerData::Ritual(Fields {
        skip_first: true,
        on_player: player_controlled,
    });
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for RitualPower {
    /// Ported in full (M0).
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atEndOfTurn(isPlayer)` (:34-40).
    fn at_end_of_turn(g: &mut Game, p: PowerRef, is_player: bool) {
        if is_player {
            // flash: cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let s = strength_power::new(owner, amount);
            let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, amount);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    /// `atEndOfRound()` (:42-52).
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        if !Self::f(g, p).on_player {
            if !Self::f(g, p).skip_first {
                let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
                let s = strength_power::new(owner, amount);
                let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, amount);
                add_to_bottom(g, Action::ApplyPower(a));
            } else {
                Self::f_mut(g, p).skip_first = false;
            }
        }
    }
}
