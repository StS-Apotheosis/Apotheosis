//! Java: com/megacrit/cardcrawl/cards/green/DodgeAndRoll.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::next_turn_block_power;

/// `DodgeAndRoll`.
pub struct DodgeAndRoll;

/// The generated id the class registers under (`CardId::DodgeAndRoll`).
pub const ID: CardId = CardId::DodgeAndRoll;

// `new DodgeAndRoll()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DodgeAndRoll {
    /// Everything it creates (GainBlockAction, ApplyPowerAction, NextTurnBlockPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        // :33
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        // :34, `new NextTurnBlockPower(p, this.block)` (the two-argument form)
        let pw = next_turn_block_power::new_2(Creature::Player, block);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), pw, block);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
