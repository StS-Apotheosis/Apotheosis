//! Java: com/megacrit/cardcrawl/powers/watcher/MarkPower.java

use crate::actions::Action;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::{CardId, PowerId};
use crate::powers::{Power, PowerClass, PowerRef};

/// `MarkPower`.
pub struct MarkPower;

/// The generated id the class registers under (`PowerId::PathToVictoryPower`).
pub const ID: PowerId = PowerId::PathToVictoryPower;

/// `new MarkPower(owner, amt)` (:15-23).
pub fn new(owner: Creature, amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amt;
    // name, updateDescription, loadRegion: text and images only
    p.ty = PowerType::Debuff;
    p
}

impl PowerClass for MarkPower {
    /// Everything it creates (LoseHPAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `triggerMarks(card)` (:31-35).
    fn trigger_marks(g: &mut Game, p: PowerRef, card: CardRef) {
        if g.cards[card].id == CardId::PathToVictory {
            // `new LoseHPAction(owner, null, amount, FIRE)`: the effect is cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let a = LoseHPAction::new(Some(owner), None, amount);
            add_to_bottom(g, Action::LoseHP(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-28): text
}
