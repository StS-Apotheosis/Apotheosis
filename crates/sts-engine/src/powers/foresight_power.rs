//! Java: com/megacrit/cardcrawl/powers/watcher/ForesightPower.java

use crate::actions::Action;
use crate::actions::common::empty_deck_shuffle_action::EmptyDeckShuffleAction;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::actions::utility::scry_action::{ScryAction, ScryOpener};
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `ForesightPower`.
pub struct ForesightPower;

/// The generated id the class registers under (`PowerId::WireheadingPower`).
pub const ID: PowerId = PowerId::WireheadingPower;

/// `new ForesightPower(owner, scryAmt)` (:15-22).
pub fn new(owner: Creature, scry_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = scry_amt;
    p
}

impl PowerClass for ForesightPower {
    /// Everything it creates (EmptyDeckShuffleAction, ScryAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:30-37).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        if g.player.draw.is_empty() {
            let a = EmptyDeckShuffleAction::new(g);
            add_to_top(g, Action::EmptyDeckShuffle(a));
        }
        // flash(): cosmetic
        let amount = g.powers[p].amount;
        // (Marked as this hook's: not Java, `ScryOpener`.)
        let a = ScryAction::new(g, amount).opened_by(ScryOpener::Foresight);
        add_to_bottom(g, Action::Scry(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-27): text
}
