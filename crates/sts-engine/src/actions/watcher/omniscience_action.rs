//! Java: com/megacrit/cardcrawl/actions/watcher/OmniscienceAction.java   [CALLS(suspend)]

use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::new_queue_card_action::NewQueueCardAction;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card::{self, CardAt};
use crate::cards::card_group;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::grid_select_screen;

/// `OmniscienceAction` (a leaf action: `Action::Omniscience`).
#[derive(Clone, Debug, PartialEq)]
pub struct OmniscienceAction {
    pub base: ActionBase,
    /// `AbstractPlayer player` (:14).
    pub player: Option<Creature>,
    /// `int playAmt` (:15).
    pub play_amt: i32,
}

impl OmniscienceAction {
    /// `new OmniscienceAction(numberOfCards)` (:17-22).
    pub fn new(number_of_cards: i32) -> Self {
        OmniscienceAction {
            base: ActionBase {
                action_type: Some(ActionType::CardManipulation), // :18
                duration: ACTION_DUR_FAST,                       // :19
                start_duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            player: Some(Creature::Player), // :20
            play_amt: number_of_cards,      // :21
        }
    }

    /// `new NewQueueCardAction(c, true, false, true)` (:47, :52): `randomTarget`, not
    /// immediate, an autoplay.
    fn queue(g: &mut Game, c: crate::cards::CardRef) {
        let mut a = NewQueueCardAction::new(c, None, false, true);
        a.random_target = true; // J:actions/utility/NewQueueCardAction.java:36-39
        add_to_bottom(g, Action::NewQueueCard(a));
    }
}

impl LeafActionClass for OmniscienceAction {
    /// Ported in full (S10b's leaf unit, on the core entry's grid sorts).
    const PORTED: bool = true;
}

impl ActionClass for OmniscienceAction {
    const CLASS: &'static str = "actions.watcher.OmniscienceAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 78 instances.
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("player", FieldType::Creature),
        FieldDecl::new("playAmt", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-62). The grid shows the draw pile sorted (no position), and the pick
    /// leaves the pile by identity (`g.know.draw.remove`).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == self.base.start_duration {
            if g.player.draw.is_empty() {
                self.base.is_done = true; // :28
            } else {
                // :30-34 `temp`: the draw pile's cards in its order (`addToTop` appends).
                let mut temp = std::mem::take(&mut g.scratch.cards);
                temp.clear();
                temp.extend_from_slice(&g.player.draw);
                card_group::sort_alphabetically(&g.cards, &mut temp, true); // :36
                card_group::sort_by_rarity_plus_status_card_type(&g.cards, &mut temp, false); // :37
                // :38 `open(temp, 1, TEXT[0], false)` → `open(temp, 1, tip, false, false, true,
                // false)` (J:screens/select/GridCardSelectScreen.java:516-522).
                grid_select_screen::open_group(g, &temp, 1, false, false, true, false);
                temp.clear();
                g.scratch.cards = temp;
                self.base.tick_duration(); // :39
            }
        } else {
            if !g.ui.grid.selected.is_empty() {
                // :43-54, a for-each over selectedCards (its body queues; it does not change
                // the selection).
                let mut i = 0;
                while i < g.ui.grid.selected.len() {
                    let c = g.ui.grid.selected[i];
                    i += 1;
                    g.cards[c].exhaust = true; // :44
                    // :45 `drawPile.group.remove(c)`
                    if g.player.draw.contains(&c) {
                        g.know.draw.remove(c); // not Java: crate::know
                    }
                    card_group::remove_card(&mut g.player.draw, c);
                    // :46 `souls.remove(c)`: R-SOUL, the soul pool is not game state (as in
                    // PlayTopCardAction).
                    Self::queue(g, c); // :47
                    // :49-53
                    let mut k = 0;
                    while k < self.play_amt - 1 {
                        let tmp = abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(c)); // :50
                        let tmp = g.cards.push(tmp);
                        g.cards[tmp].purge_on_use = true; // :51
                        Self::queue(g, tmp); // :52
                        k += 1;
                    }
                }
                g.ui.grid.selected.clear(); // :56
                card_group::refresh_hand_layout(g); // :57
            }
            self.base.tick_duration(); // :60
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(self.player), Value::Int(self.play_amt as i64)]
    }
}
