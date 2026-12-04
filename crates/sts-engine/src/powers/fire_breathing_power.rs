//! Java: com/megacrit/cardcrawl/powers/FireBreathingPower.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::cards::damage_info::create_damage_matrix;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{CardType, DamageType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `FireBreathingPower`.
pub struct FireBreathingPower;

/// The generated id the class registers under (`PowerId::FireBreathing`).
pub const ID: PowerId = PowerId::FireBreathing;

/// `new FireBreathingPower(owner, newAmount)` (:15-22): the base type (BUFF) and priority.
pub fn new(owner: Creature, new_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = new_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for FireBreathingPower {
    /// Everything it creates (DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onCardDraw(card)` (:30-39): a drawn status or curse queues a THORNS hit of `amount` on
    /// every room monster, at the bottom. The matrix is built now and pure (no `applyPowers`),
    /// one entry per room monster; the source is null and the action fast (`ACTION_DUR_XFAST`).
    fn on_card_draw(g: &mut Game, p: PowerRef, card: CardRef) {
        let ty = g.cards[card].card_type();
        if ty == CardType::Status || ty == CardType::Curse {
            // flash: cosmetic
            let amount = g.powers[p].amount;
            let damage = create_damage_matrix(g, amount, true);
            // AttackEffect.FIRE: cosmetic
            let a = DamageAllEnemiesAction::new(None, Some(damage), DamageType::Thorns, true);
            add_to_bottom(g, Action::DamageAllEnemies(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-27): text
}
