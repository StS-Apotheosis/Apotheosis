//! Java: com/megacrit/cardcrawl/actions/watcher/MeditateAction.java   [CALLS(suspend)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::grid_select_screen;

/// `MeditateAction` (a leaf action: `Action::Meditate`).
#[derive(Clone, Debug, PartialEq)]
pub struct MeditateAction {
    pub base: ActionBase,
    /// `AbstractPlayer player` (:14).
    pub player: Option<Creature>,
    /// `int numberOfCards` (:15).
    pub number_of_cards: i32,
    /// `boolean optional` (:16).
    pub optional: bool,
}

impl MeditateAction {
    /// `new MeditateAction(numberOfCards)` (:18-23).
    pub fn new(number_of_cards: i32) -> Self {
        MeditateAction {
            base: ActionBase {
                action_type: Some(ActionType::CardManipulation),
                duration: ACTION_DUR_FAST,
                start_duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            // `AbstractDungeon.player`
            player: Some(Creature::Player),
            number_of_cards,
            // the field's initialiser (:16); no constructor sets it
            optional: false,
        }
    }
}

impl LeafActionClass for MeditateAction {
    /// Everything it creates (the grid select over the discard pile) is core.
    const PORTED: bool = true;
}

impl ActionClass for MeditateAction {
    const CLASS: &'static str = "actions.watcher.MeditateAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 76 instances.
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("player", FieldType::Creature),
        FieldDecl::new("numberOfCards", FieldType::Int),
        FieldDecl::new("optional", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:26-90).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == self.base.start_duration {
            if !g.player.discard.is_empty() && self.number_of_cards > 0 {
                if g.player.discard.len() as i32 <= self.number_of_cards && !self.optional {
                    // :30-35: `cardsToMove`, a copy of the pile, each card retained as it is
                    // copied (moved or not).
                    let mut cards = std::mem::take(&mut g.scratch.cards);
                    cards.clear();
                    cards.extend_from_slice(&g.player.discard);
                    for &c in &cards {
                        g.cards[c].retain = true;
                    }
                    // :37-44: into the hand unless it holds 10; `lighten`: display.
                    for &c in &cards {
                        if g.player.hand.len() < 10 {
                            card_group::add_to_hand(g, c);
                            card_group::remove_card(&mut g.player.discard, c);
                        }
                    }
                    cards.clear();
                    g.scratch.cards = cards;
                    self.base.is_done = true;
                } else {
                    // :48-58: every overload here is either `open(discardPile, numberOfCards,
                    // tip, false)` (canCancel true, no button in combat) or, optional, the
                    // any-number grid (:50, :55; `optional` is never set, :16). The tip is text.
                    if self.optional {
                        grid_select_screen::open_any_number(
                            g,
                            Pile::Discard,
                            self.number_of_cards,
                            true,
                        );
                    } else {
                        grid_select_screen::open(
                            g,
                            Pile::Discard,
                            self.number_of_cards,
                            false,
                            false,
                            true,
                            false,
                        );
                    }
                    self.base.tick_duration();
                }
            } else {
                self.base.is_done = true;
            }
        } else {
            if !g.ui.grid.selected.is_empty() {
                // :67-76, a for-each over selectedCards: retained only if it moved; `lighten`,
                // `unhover`: display.
                let mut i = 0;
                while i < g.ui.grid.selected.len() {
                    let c = g.ui.grid.selected[i];
                    i += 1;
                    if g.player.hand.len() < 10 {
                        card_group::add_to_hand(g, c);
                        g.cards[c].retain = true;
                        card_group::remove_card(&mut g.player.discard, c);
                    }
                }
                // :78-82 the discard pile's unhover and target position: display
                g.ui.grid.selected.clear();
                card_group::refresh_hand_layout(g);
            }
            self.base.tick_duration();
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(self.player),
            Value::Int(self.number_of_cards as i64),
            Value::Bool(self.optional),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/watcher/MeditateAction.java:29-46): the whole-pile branch marks every
    //! card of the discard pile `retain` as it is copied (:32-35), before the moves, so a card a
    //! full hand leaves in the discard pile is retained too (:38-41). Lockstep did not reach a
    //! full hand there: the played Meditate has left the hand.

    use super::*;
    use crate::cards::abstract_card;
    use crate::generated::ids::{CardId, EncounterId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g.am.actions.clear();
        g
    }

    fn new_card(g: &mut Game) -> crate::cards::CardRef {
        let card = abstract_card::make_copy(CardId::DefendR, &mut g.ids);
        g.cards.push(card)
    }

    #[test]
    fn a_full_hand_leaves_the_pile_retained() {
        let mut g = game();
        while g.player.hand.len() < 10 {
            let c = new_card(&mut g);
            g.player.hand.push(c);
        }
        let d = new_card(&mut g);
        g.player.discard.push(d);
        let mut a = MeditateAction::new(1);
        a.update(&mut g);
        assert!(a.base.is_done);
        assert_eq!(g.player.discard, vec![d]);
        assert_eq!(g.player.hand.len(), 10);
        assert!(g.cards[d].retain);
    }

    #[test]
    fn the_whole_pile_moves_retained_when_it_is_small() {
        let mut g = game();
        let (d1, d2) = (new_card(&mut g), new_card(&mut g));
        g.player.discard.extend([d1, d2]);
        let n = g.player.hand.len();
        let mut a = MeditateAction::new(2);
        a.update(&mut g);
        assert!(a.base.is_done);
        assert!(g.player.discard.is_empty());
        assert_eq!(g.player.hand.len(), n + 2);
        assert!(g.cards[d1].retain && g.cards[d2].retain);
        // An empty discard pile: done at once, nothing opened (:62-64).
        let mut a = MeditateAction::new(1);
        a.update(&mut g);
        assert!(a.base.is_done);
        assert!(!g.ui.is_screen_up);
    }
}
