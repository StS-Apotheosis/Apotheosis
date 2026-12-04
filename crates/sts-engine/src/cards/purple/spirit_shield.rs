//! Java: com/megacrit/cardcrawl/cards/purple/SpiritShield.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SpiritShield`.
pub struct SpiritShield;

/// The generated id the class registers under (`CardId::SpiritShield`).
pub const ID: CardId = CardId::SpiritShield;

// `new SpiritShield()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SpiritShield {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :33 `this.applyPowers()` (the dispatcher: this class's override)
        abstract_card::apply_powers(g, c);
        let block = g.cards[c].block;
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
    }

    /// `applyPowers()` (:38-51).
    fn apply_powers(g: &mut Game, c: CardRef) {
        // :39-45 the other cards of the hand
        let mut count: i32 = 0;
        for &h in &g.player.hand {
            if h != c {
                count += 1;
            }
        }
        // :47 (Java int multiplication)
        g.cards[c].base_block = count.wrapping_mul(g.cards[c].magic);
        abstract_card::apply_powers_base(g, c);
        // :49-50 rawDescription, initializeDescription: text
    }

    /// `upgrade()` (:54-59).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:62-64): the constructor (`new`)
}
