//! Java: com/megacrit/cardcrawl/powers/DarkEmbracePower.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::monsters::monster_group;
use crate::powers::{Power, PowerClass, PowerRef};

/// `DarkEmbracePower`.
pub struct DarkEmbracePower;

/// The generated id the class registers under (`PowerId::DarkEmbrace`).
pub const ID: PowerId = PowerId::DarkEmbrace;

/// `new DarkEmbracePower(owner, amount)` (:16-23).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for DarkEmbracePower {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onExhaust(card)` (:35-40).
    fn on_exhaust(g: &mut Game, p: PowerRef, _card: CardRef) {
        if !monster_group::are_monsters_basically_dead(g) {
            // flash: cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let a = DrawCardAction::new(g, Some(owner), amount, false);
            add_to_bottom(g, Action::DrawCard(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-32): text
}
