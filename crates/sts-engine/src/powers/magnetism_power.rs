//! Java: com/megacrit/cardcrawl/powers/MagnetismPower.java
//!
//! A random generator (`docs/PORTING.md` step 7): each turn start it draws `amount` colorless
//! cards from the combat pool (`returnTrulyRandomColorlessCardInCombat`), whose one choke point
//! stops the episode on an unported pick under Exact content.

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::helpers::card_library;
use crate::monsters::monster_group;
use crate::powers::{Power, PowerClass, PowerRef};

/// `MagnetismPower`.
pub struct MagnetismPower;

/// The generated id the class registers under (`PowerId::Magnetism`).
pub const ID: PowerId = PowerId::Magnetism;

/// `new MagnetismPower(owner, cardAmount)` (:16-23).
pub fn new(owner: Creature, card_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = card_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for MagnetismPower {
    /// Everything it creates is ported: MakeTempCardInHandAction, and the drawn colorless card,
    /// whose class the pool draw checks.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:26-34): unless every monster is basically dead, `amount` times a
    /// random colorless card (`makeCopy()` of the pool's instance, drawn now) into the hand
    /// through `MakeTempCardInHandAction(card, 1, false)`, at the bottom.
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        if !monster_group::are_monsters_basically_dead(g) {
            // flash: cosmetic
            let mut i = 0;
            while i < g.powers[p].amount {
                let Some(id) = abstract_dungeon::return_truly_random_colorless_card_in_combat(g)
                else {
                    return;
                };
                let c = card_library::get_card_make_copy_in(g, id);
                let c = g.cards.push(c);
                // `new MakeTempCardInHandAction(card, 1, false)`
                // (J:actions/common/MakeTempCardInHandAction.java:45-48): `this(card, amount)`,
                // then `isOtherCardInCenter = false`.
                let mut a = MakeTempCardInHandAction::new(g, c, 1);
                a.is_other_card_in_center = false;
                add_to_bottom(g, Action::MakeTempCardInHand(a));
                i += 1;
            }
        }
    }

    /// `stackPower(stackAmount)` (:37-40): no `amount == -1` guard.
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // fontScale: cosmetic
        let pw = &mut g.powers[p];
        pw.amount = pw.amount.wrapping_add(amount);
    }

    // Overrides with no logic to port:
    //   updateDescription (:43-49): text
}
