//! Java: com/megacrit/cardcrawl/cards/purple/EmptyBody.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::actions::watcher::not_stance_check_action::NotStanceCheckAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, StanceId};
use crate::monsters::MonRef;

/// `EmptyBody`.
pub struct EmptyBody;

/// The generated id the class registers under (`CardId::EmptyBody`).
pub const ID: CardId = CardId::EmptyBody;

// `new EmptyBody()` (:18-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for EmptyBody {
    /// Everything it creates (GainBlockAction, NotStanceCheckAction with its VFXAction,
    /// ChangeStanceAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-39): the block, the check that queues the VFXAction(EmptyStanceEffect, 0.1F)
    /// unless the stance is Neutral, then Neutral, all at the bottom.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        let a = NotStanceCheckAction::new(
            StanceId::Neutral.java_id(),
            Action::cosmetic(CosmeticClass::Vfx),
        );
        add_to_bottom(g, Action::NotStanceCheck(a));
        let a = ChangeStanceAction::new(StanceId::Neutral);
        add_to_bottom(g, Action::ChangeStance(a));
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:42-44): the constructor (`new`)
}
