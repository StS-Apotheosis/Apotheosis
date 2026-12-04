//! Java: com/megacrit/cardcrawl/cards/blue/ConserveBattery.java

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
use crate::powers::energized_blue_power;

/// `ConserveBattery`.
pub struct ConserveBattery;

/// The generated id the class registers under (`CardId::ConserveBattery`).
pub const ID: CardId = CardId::ConserveBattery;

// `new ConserveBattery()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ConserveBattery {
    /// Everything it creates (GainBlockAction, ApplyPowerAction, EnergizedBluePower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :33
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        // :34, `new EnergizedBluePower(p, 1)`
        let e = energized_blue_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), e, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
