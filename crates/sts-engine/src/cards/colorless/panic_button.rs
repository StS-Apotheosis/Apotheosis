//! Java: com/megacrit/cardcrawl/cards/colorless/PanicButton.java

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
use crate::powers::no_block_power;

/// `PanicButton`.
pub struct PanicButton;

/// The generated id the class registers under (`CardId::PanicButton`).
pub const ID: CardId = CardId::PanicButton;

// `new PanicButton()` (:16-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for PanicButton {
    /// Ported in full (M3 track X): everything it creates (GainBlockAction, ApplyPowerAction,
    /// NoBlockPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38): the block, then `NoBlockPower(p, magicNumber, false)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let (block, magic) = (g.cards[c].block, g.cards[c].magic);
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
        let pw = no_block_power::new(g, Creature::Player, magic, false);
        let a = ApplyPowerAction::new(g, p, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 10);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
