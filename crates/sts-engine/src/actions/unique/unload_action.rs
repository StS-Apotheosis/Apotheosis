//! Java: com/megacrit/cardcrawl/actions/unique/UnloadAction.java   [CALLS(single)]

use crate::actions::common::discard_specific_card_action::DiscardSpecificCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ui_consts::ACTION_DUR_FAST;

/// `UnloadAction` (a leaf action: `Action::Unload`).
#[derive(Clone, Debug, PartialEq)]
pub struct UnloadAction {
    pub base: ActionBase,
}

impl UnloadAction {
    /// `new UnloadAction(source)` (:11-14).
    pub fn new(source: Option<Creature>) -> Self {
        UnloadAction {
            base: ActionBase {
                source,
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
        }
    }
}

impl LeafActionClass for UnloadAction {
    /// Everything it creates (DiscardSpecificCardAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for UnloadAction {
    const CLASS: &'static str = "actions.unique.UnloadAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 29 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-27).
    ///
    /// Every non-attack in hand, left to right, puts its DiscardSpecificCardAction on top (so
    /// the rightmost is discarded first). There is no `tickDuration`: the first call ends it.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            // :19-23, an enhanced-for over `hand.group`; the body only queues.
            let mut i = 0;
            while i < g.player.hand.len() {
                let cme_len = g.player.hand.len();
                let c = g.player.hand[i];
                if g.cards[c].card_type() != CardType::Attack {
                    let a = DiscardSpecificCardAction::new(c);
                    add_to_top(g, Action::DiscardSpecificCard(a));
                }
                i += 1;
                crate::cme_guard!(cme_len, g.player.hand.len(), i);
            }
            self.base.is_done = true; // :25
        }
    }
}
