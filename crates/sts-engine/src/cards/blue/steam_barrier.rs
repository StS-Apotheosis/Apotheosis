//! Java: com/megacrit/cardcrawl/cards/blue/SteamBarrier.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::modify_block_action::ModifyBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SteamBarrier`.
pub struct SteamBarrier;

/// The generated id the class registers under (`CardId::Steam`).
pub const ID: CardId = CardId::Steam;

// `new SteamBarrier()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SteamBarrier {
    /// Everything it creates (GainBlockAction, ModifyBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let (block, uuid) = (g.cards[c].block, g.cards[c].uuid);
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        add_to_bottom(g, Action::ModifyBlock(ModifyBlockAction::new(uuid, -1)));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
