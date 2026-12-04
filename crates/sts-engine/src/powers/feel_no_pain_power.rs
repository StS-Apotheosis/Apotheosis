//! Java: com/megacrit/cardcrawl/powers/FeelNoPainPower.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `FeelNoPainPower`.
pub struct FeelNoPainPower;

/// The generated id the class registers under (`PowerId::FeelNoPain`).
pub const ID: PowerId = PowerId::FeelNoPain;

/// `new FeelNoPainPower(owner, amount)` (:16-23).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for FeelNoPainPower {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onExhaust(card)` (:31-34): `new GainBlockAction(owner, amount, Settings.FAST_MODE)`.
    fn on_exhaust(g: &mut Game, p: PowerRef, _card: CardRef) {
        // flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let a = GainBlockAction::with_target_fast(Some(owner), amount, true);
        add_to_bottom(g, Action::GainBlock(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-28): text
}
