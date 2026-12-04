//! Java: com/megacrit/cardcrawl/powers/HelloPower.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::events;
use crate::game::Game;
use crate::generated::enums::CardRarity;
use crate::generated::ids::PowerId;
use crate::helpers::card_library;
use crate::monsters::monster_group;
use crate::powers::{Power, PowerClass, PowerRef};
use crate::rng::Stream;

/// `HelloPower`.
pub struct HelloPower;

/// The generated id the class registers under (`PowerId::Hello`).
pub const ID: PowerId = PowerId::Hello;

/// `new HelloPower(owner, cardAmt)` (:16-23).
pub fn new(owner: Creature, card_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = card_amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for HelloPower {
    /// Ported in full. Its card comes from the common pool (`getCard(COMMON, cardRandomRng)`),
    /// a random generator (docs/PORTING.md step 7): an empty pool stops the episode at the draw,
    /// an unported pick at MakeTempCardInHandAction's content gate.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:26-36).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        if !monster_group::are_monsters_basically_dead(g) {
            // flash: cosmetic
            let mut i = 0;
            while i < g.powers[p].amount {
                // :32, `AbstractDungeon.getCard(COMMON, cardRandomRng).makeCopy()`: one
                // `cardRandomRng.random(size - 1)` into `commonCardPool` (J:dungeons/
                // AbstractDungeon.java:1617-1620; J:cards/CardGroup.java:553-555).
                let Some(id) =
                    events::get_card_or_stop(g, CardRarity::Common, Stream::CardRandomRng)
                else {
                    return;
                };
                let c = card_library::get_card_make_copy_in(g, id);
                let c = g.cards.push(c);
                // `new MakeTempCardInHandAction(card, 1, false)` (J:actions/common/
                // MakeTempCardInHandAction.java:45-48): the amount-1 form with
                // `isOtherCardInCenter` false.
                let a = MakeTempCardInHandAction::new_centered(g, c, false);
                add_to_bottom(g, Action::MakeTempCardInHand(a));
                i += 1;
            }
        }
    }

    /// `stackPower(stackAmount)` (:39-42).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // fontScale: cosmetic
        g.powers[p].amount = g.powers[p].amount.wrapping_add(amount);
    }

    // Overrides with no logic to port:
    //   updateDescription (:45-51): text
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/HelloPower.java:26-36): with every monster basically dead the power
    //! draws nothing and queues nothing (lockstep never reaches it: the turn does not start after
    //! the last kill); otherwise one `cardRandomRng` draw and one MakeTempCardInHandAction per
    //! stack, at the bottom.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn run(amount: i32, dead: bool) -> (usize, u64) {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        if dead {
            for m in g.mons.list.iter_mut() {
                m.c.is_dying = true;
            }
        }
        let r = g.powers.alloc(new(Creature::Player, amount));
        g.player.c.powers.push(r);
        let before = g.rng.get(Stream::CardRandomRng).counter;
        <HelloPower as PowerClass>::at_start_of_turn(&mut g, r);
        assert!(
            g.am.actions
                .iter()
                .all(|a| matches!(a, Action::MakeTempCardInHand(_)))
        );
        let draws = g.rng.get(Stream::CardRandomRng).counter - before;
        (g.am.actions.len(), draws as u64)
    }

    #[test]
    fn one_card_per_stack_and_none_when_the_monsters_are_basically_dead() {
        assert_eq!(run(1, false), (1, 1));
        assert_eq!(run(3, false), (3, 3));
        assert_eq!(run(2, true), (0, 0));
    }
}
