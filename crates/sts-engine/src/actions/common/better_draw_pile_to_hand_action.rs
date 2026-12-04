//! Java: com/megacrit/cardcrawl/actions/common/BetterDrawPileToHandAction.java   [CALLS(suspend)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::grid_select_screen;

/// The hand size that sends the card to the discard pile instead (the literal 10, :42, :80).
const HAND_LIMIT: usize = 10;

/// `BetterDrawPileToHandAction` (a leaf action: `Action::BetterDrawPileToHand`).
#[derive(Clone, Debug, PartialEq)]
pub struct BetterDrawPileToHandAction {
    pub base: ActionBase,
    /// `AbstractPlayer player` (:14).
    pub player: Option<Creature>,
    /// `int numberOfCards` (:15).
    pub number_of_cards: i32,
    /// `boolean optional` (:16).
    pub optional: bool,
}

impl BetterDrawPileToHandAction {
    /// `new BetterDrawPileToHandAction(numberOfCards, optional)` (:18-24).
    pub fn new(number_of_cards: i32, optional: bool) -> Self {
        BetterDrawPileToHandAction {
            base: ActionBase {
                action_type: Some(ActionType::CardManipulation), // :19
                duration: ACTION_DUR_FAST,                       // :20
                start_duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            player: Some(Creature::Player), // :21
            number_of_cards,                // :22
            optional,                       // :23
        }
    }

    /// `new BetterDrawPileToHandAction(numberOfCards)` (:26-28).
    pub fn new_2(number_of_cards: i32) -> Self {
        Self::new(number_of_cards, false)
    }

    /// The per-card block of both loops (:42-47, :80-85): to the discard pile at a full hand
    /// (`createHandIsFullDialog`: display), else `drawPile.moveToHand(c, drawPile)`.
    fn to_hand(g: &mut Game, c: CardRef) {
        if g.player.hand.len() == HAND_LIMIT {
            card_group::move_to_discard_pile(g, Pile::Draw, c);
        } else {
            card_group::move_to_hand_from(g, Pile::Draw, c);
        }
    }
}

impl LeafActionClass for BetterDrawPileToHandAction {
    /// Ported in full (S10b's leaf unit, on the core entry's grid sorts).
    const PORTED: bool = true;
}

impl ActionClass for BetterDrawPileToHandAction {
    const CLASS: &'static str = "actions.common.BetterDrawPileToHandAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 43 instances.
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

    /// `update()` (:31-94).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == self.base.start_duration {
            // :33
            if !g.player.draw.is_empty() && self.number_of_cards > 0 {
                if g.player.draw.len() as i32 <= self.number_of_cards && !self.optional {
                    // :35-48 `cardsToMove`, a copy of the pile in its order; a for-each over it.
                    let mut cards = std::mem::take(&mut g.scratch.cards);
                    cards.clear();
                    cards.extend_from_slice(&g.player.draw);
                    for &c in &cards {
                        Self::to_hand(g, c);
                    }
                    cards.clear();
                    g.scratch.cards = cards;
                    self.base.is_done = true; // :50
                } else {
                    // :52-56 `temp`: the draw pile's cards in its order.
                    let mut temp = std::mem::take(&mut g.scratch.cards);
                    temp.clear();
                    temp.extend_from_slice(&g.player.draw);
                    card_group::sort_alphabetically(&g.cards, &mut temp, true); // :58
                    card_group::sort_by_rarity_plus_status_card_type(&g.cards, &mut temp, false); // :59
                    if self.optional {
                        // :62, :67 `open(temp, n, true, msg)`: any number up to n.
                        grid_select_screen::open_group_any_number(
                            g,
                            &temp,
                            self.number_of_cards,
                            true,
                        );
                    } else {
                        // :64, :69 `open(temp, n, msg, false)` → `open(temp, n, msg, false,
                        // false, true, false)` (J:screens/select/GridCardSelectScreen.java:516-522).
                        grid_select_screen::open_group(
                            g,
                            &temp,
                            self.number_of_cards,
                            false,
                            false,
                            true,
                            false,
                        );
                    }
                    temp.clear();
                    g.scratch.cards = temp;
                    self.base.tick_duration(); // :72
                }
            } else {
                self.base.is_done = true; // :75
            }
        } else {
            if !g.ui.grid.selected.is_empty() {
                // :79-86, a for-each over selectedCards (its body changes the piles only).
                let mut i = 0;
                while i < g.ui.grid.selected.len() {
                    let c = g.ui.grid.selected[i];
                    i += 1;
                    Self::to_hand(g, c);
                }
                g.ui.grid.selected.clear(); // :88
                card_group::refresh_hand_layout(g); // :89
            }
            self.base.tick_duration(); // :92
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
