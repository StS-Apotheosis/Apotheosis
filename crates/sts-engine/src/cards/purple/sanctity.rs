//! Java: com/megacrit/cardcrawl/cards/purple/Sanctity.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::sanctity_action::SanctityAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Sanctity`.
pub struct Sanctity;

/// The generated id the class registers under (`CardId::Sanctity`).
pub const ID: CardId = CardId::Sanctity;

// `new Sanctity()` (:16-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Sanctity {
    /// Everything it creates (GainBlockAction, SanctityAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-37).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let (block, magic) = (g.cards[c].block, g.cards[c].magic);
        // :35 the two-argument GainBlockAction(p, block): no source
        let a = GainBlockAction::with_target(Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        add_to_bottom(g, Action::Sanctity(SanctityAction::new(magic)));
    }

    /// `upgrade()` (:51-56).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   triggerOnGlowCheck (:40-48): card glow (rendering)
    //   makeCopy (:59-61): the constructor (`new`)
}
