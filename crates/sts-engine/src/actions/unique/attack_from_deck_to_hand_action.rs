//! Java: com/megacrit/cardcrawl/actions/unique/AttackFromDeckToHandAction.java   [CALLS(suspend)]
//!
//! Secret Weapon: an attack from the draw pile into the hand (directly when the draw pile holds
//! one, else picked on a grid). The grid's `targetGroup` is a new UNSPECIFIED group (`tmp`)
//! of the draw pile's attacks, each inserted with `addToRandomSpot` on `cardRandomRng`
//! (J:cards/CardGroup.java:512-518): a group that is no pile ([`GridSelectScreen::group`]). With a
//! full hand (10) the card goes to the discard pile instead.
//!
//! [`GridSelectScreen::group`]: crate::screens::grid_select_screen::GridSelectScreen::group

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ui_consts::ACTION_DUR_MED;
use crate::screens::grid_select_screen;
use crate::{rng, site};

/// The hand size that sends the card to the discard pile instead (the literal 10, :38, :64).
const HAND_LIMIT: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct AttackFromDeckToHandAction {
    pub base: ActionBase,
    /// `p` (`AbstractDungeon.player`, the field initialiser, :15).
    pub p: Creature,
}

impl AttackFromDeckToHandAction {
    /// `new AttackFromDeckToHandAction(amount)` (:17-21): `setValues(p, player, amount)`, CARD_MANIPULATION,
    /// `ACTION_DUR_MED`.
    pub fn new(amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), Some(Creature::Player), amount);
        base.action_type = Some(ActionType::CardManipulation);
        base.duration = ACTION_DUR_MED;
        AttackFromDeckToHandAction {
            base,
            p: Creature::Player,
        }
    }
}

/// `tmp.addToRandomSpot(c)` (J:cards/CardGroup.java:512-518) on the action's own group: appended
/// to an empty group, else inserted at `cardRandomRng.random(size - 1)` (never on top).
fn add_to_random_spot(g: &mut Game, tmp: &mut Vec<CardRef>, c: CardRef) {
    if tmp.is_empty() {
        tmp.push(c);
    } else {
        let i = rng!(
            g,
            CardRandomRng.random(tmp.len() as i32 - 1),
            site!("CardGroup#addToRandomSpot")
        );
        tmp.insert(i as usize, c);
    }
}

/// `drawPile.removeCard(c)` (J:cards/CardGroup.java:176-185, a non-master group: `group.remove`).
fn remove_from_draw_pile(g: &mut Game, c: CardRef) {
    if g.player.draw.contains(&c) {
        g.know.draw.remove(c); // not Java: crate::know
    }
    card_group::remove_card(&mut g.player.draw, c);
}

impl ActionClass for AttackFromDeckToHandAction {
    const CLASS: &'static str = "actions.unique.AttackFromDeckToHandAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("p", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:23-82).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_MED {
            // :26-32 `tmp` (the reusable scratch list: no allocation).
            let mut tmp = std::mem::take(&mut g.scratch.cards);
            tmp.clear();
            for i in 0..g.player.draw.len() {
                let c = g.player.draw[i];
                if g.cards[c].card_type() == CardType::Attack {
                    add_to_random_spot(g, &mut tmp, c);
                }
            }
            if tmp.is_empty() {
                self.base.is_done = true;
            } else if tmp.len() == 1 {
                // :36-55 `tmp.getTopCard()`. unhover, lighten, setAngle, draw scales, positions:
                // display.
                let card = *tmp.last().expect("one card");
                g.tally.deck_to_hand[0] += 1; // not Java: game::Tally (an attack from a hidden spot)
                if g.player.hand.len() == HAND_LIMIT {
                    card_group::move_to_discard_pile(g, Pile::Draw, card);
                    // createHandIsFullDialog(): a ThoughtBubble (display)
                } else {
                    remove_from_draw_pile(g, card);
                    g.player.hand.push(card);
                    card_group::refresh_hand_layout(g);
                    card_group::apply_powers_hand(g);
                }
                self.base.is_done = true;
            } else {
                // :57 `open(tmp, amount, TEXT[0], false)` → `open(tmp, amount, msg, false, false,
                // true, false)` (J:screens/select/GridCardSelectScreen.java:516-522).
                grid_select_screen::open_group(
                    g,
                    &tmp,
                    self.base.amount,
                    false,
                    false,
                    true,
                    false,
                );
                self.base.tick_duration();
            }
            tmp.clear();
            g.scratch.cards = tmp;
        } else {
            if !g.ui.grid.selected.is_empty() {
                // :62-74, a for-each over selectedCards (its body changes the piles only).
                let mut i = 0;
                while i < g.ui.grid.selected.len() {
                    let c = g.ui.grid.selected[i];
                    i += 1;
                    // unhover: display
                    if g.player.hand.len() == HAND_LIMIT {
                        card_group::move_to_discard_pile(g, Pile::Draw, c);
                        // createHandIsFullDialog(): display
                    } else {
                        remove_from_draw_pile(g, c);
                        g.player.hand.push(c);
                    }
                    card_group::refresh_hand_layout(g);
                    card_group::apply_powers_hand(g);
                }
                g.ui.grid.selected.clear();
                card_group::refresh_hand_layout(g);
            }
            self.base.tick_duration();
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(Some(self.p))]
    }
}
