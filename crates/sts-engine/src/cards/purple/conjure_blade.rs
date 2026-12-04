//! Java: com/megacrit/cardcrawl/cards/purple/ConjureBlade.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::conjure_blade_action::ConjureBladeAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `ConjureBlade`.
pub struct ConjureBlade;

/// The generated id the class registers under (`CardId::ConjureBlade`).
pub const ID: CardId = CardId::ConjureBlade;

// `new ConjureBlade()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ConjureBlade {
    /// Everything it creates (ConjureBladeAction, Expunger) is ported; `cardsToPreview = new
    /// Expunger()` (:27) is display.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-38).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let card = &g.cards[c];
        let (free, energy_on_use) = (card.free_to_play_once, card.energy_on_use);
        let p = Some(Creature::Player);
        let a = if card.upgraded {
            // `this.energyOnUse + 1`: a Java int
            ConjureBladeAction::new(p, free, energy_on_use.wrapping_add(1))
        } else {
            ConjureBladeAction::new(p, free, energy_on_use)
        };
        add_to_bottom(g, Action::ConjureBlade(a));
    }

    /// `upgrade()` (:41-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // rawDescription, initializeDescription(): text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
