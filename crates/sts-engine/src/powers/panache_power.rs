//! Java: com/megacrit/cardcrawl/powers/PanachePower.java
//!
//! `amount` counts down the cards left this turn (`CARD_AMT` = 5, :18); every fifth card played
//! deals `damage` to every monster. Stacking adds to `damage`, never to `amount`.

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::cards::CardRef;
use crate::cards::damage_info::create_damage_matrix;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `PanachePower`.
pub struct PanachePower;

/// The generated id the class registers under (`PowerId::Panache`).
pub const ID: PowerId = PowerId::Panache;

/// `CARD_AMT` (:18): the cards per trigger, and the value `amount` is reset to.
const CARD_AMT: i32 = 5;

crate::java_fields! {
    /// J:powers/PanachePower.java:19
    pub struct Fields {
        damage: i32 = "damage",
    }
}

/// `new PanachePower(owner, damage)` (:21-29): `amount` 5 (the literal, :25).
pub fn new(owner: Creature, damage: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = CARD_AMT;
    p.data = PowerData::Panache(Fields { damage });
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for PanachePower {
    /// Everything it creates (DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `stackPower(stackAmount)` (:41-45): `damage += stackAmount`; `amount` is unchanged.
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // fontScale: cosmetic; updateDescription: text
        let f = Self::f_mut(g, p);
        f.damage = f.damage.wrapping_add(amount);
    }

    /// `onUseCard(card, action)` (:48-64): one card fewer to go; at 0 the count goes back to 5
    /// and a pure THORNS `damage` hit on every monster (the matrix built now, the player as the
    /// source) goes to the bottom.
    fn on_use_card(g: &mut Game, p: PowerRef, _card: CardRef, _action: &mut UseCardAction) {
        let pw = &mut g.powers[p];
        pw.amount = pw.amount.wrapping_sub(1);
        if pw.amount == 0 {
            // flash: cosmetic
            pw.amount = CARD_AMT;
            let damage = Self::f(g, p).damage;
            let matrix = create_damage_matrix(g, damage, true);
            // AttackEffect.SLASH_DIAGONAL: cosmetic
            let a = DamageAllEnemiesAction::new(
                Some(Creature::Player),
                Some(matrix),
                DamageType::Thorns,
                false,
            );
            add_to_bottom(g, Action::DamageAllEnemies(a));
        }
        // updateDescription: text
    }

    /// `atStartOfTurn()` (:67-70): the count goes back to 5.
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        g.powers[p].amount = CARD_AMT;
        // updateDescription: text
    }

    // Overrides with no logic to port:
    //   updateDescription (:32-38): text
}
