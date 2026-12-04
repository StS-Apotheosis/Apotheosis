//! Java: com/megacrit/cardcrawl/powers/watcher/VigorPower.java (a Watcher power; Akabeko is the
//! Ironclad's only source).

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{CardType, DamageType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `VigorPower`.
pub struct VigorPower;

/// The generated id the class registers under (`PowerId::Vigor`).
pub const ID: PowerId = PowerId::Vigor;

/// `new VigorPower(owner, amount)` (:16-25): BUFF, not turn-based.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Buff;
    p.is_turn_based = false;
    p
}

impl PowerClass for VigorPower {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atDamageGive(damage, type)` (:33-36): `damage + (float) amount` for NORMAL (`i2f`,
    /// `fadd`; javap).
    fn at_damage_give(g: &Game, p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        if ty == DamageType::Normal {
            damage + g.powers[p].amount as f32
        } else {
            damage
        }
    }

    /// `onUseCard(card, action)` (:39-44): an Attack queues the removal by id at the bottom.
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack {
            // flash: cosmetic
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:28-30): text
}
