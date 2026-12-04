//! Java: com/megacrit/cardcrawl/screens/select/HandCardSelectScreen.java — the in-combat hand
//! select (DESIGN §4.10): `open` (all overloads) with `prep`, the per-pass `update()` with its
//! pick (`selectHoveredCard`) and confirm branches, the confirm button's enable logic
//! (`refreshSelectedCards`, `updateSelectedCards`), and `reopen`. Everything else the class does is
//! display or input polling: hover and drag, card positions and draw scales, the message text,
//! the upgrade preview card, the arrows, the peek button and controller mode.
//!
//! **Inputs.** A pick is the hotkey path the oracle injects (`hotkeyCheck` → `selectHoveredCard`,
//! :421-428) and a confirm is the confirm button's click (:83-114); `input::apply_input` stores
//! the click in [`HandCardSelectScreen::click`] and this screen's `update()` consumes it in the
//! next pass's screen stage, where Java consumes the click (DESIGN §4.3). There is no deselect
//! (the selected-card click of `updateSelectedCards`, :459-472): it reorders the hand, and
//! neither engine offers it (DESIGN §4.10).
//!
//! **Pinned off:** `Settings.FAST_HAND_CONF` (V13), so the auto-close (`waitThenClose`, :59-81)
//! never runs; controller mode; `PeekButton.isPeeking`.

use crate::actions::game_action_manager;
use crate::cards::{CardRef, card_group};
use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CurrentScreen;

/// A click on the screen, injected by `input::apply_input` and consumed by the next [`update`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandClick {
    /// The hotkey of hand position `i` (`InputActionSet.selectCardActions[i]`).
    Pick(usize),
    /// `button.hb.clicked`.
    Confirm,
}

/// `AbstractDungeon.handCardSelectScreen`: the fields game logic reads. The initial values are the
/// field initialisers of a new screen object (:27-41; `CardSelectConfirmButton.isDisabled = true`,
/// J:ui/buttons/CardSelectConfirmButton.java:28).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandCardSelectScreen {
    /// `numCardsToSelect` (:27).
    pub num_cards_to_select: i32,
    /// `selectedCards.group` (:28), in order.
    pub selected: Vec<CardRef>,
    /// `wereCardsRetrieved` (:32).
    pub were_cards_retrieved: bool,
    /// `canPickZero` (:33).
    pub can_pick_zero: bool,
    /// `upTo` (:34).
    pub up_to: bool,
    /// `anyNumber` (:38).
    pub any_number: bool,
    /// `forTransform` (:39).
    pub for_transform: bool,
    /// `forUpgrade` (:40).
    pub for_upgrade: bool,
    /// `button.isDisabled`: whether the confirm button ignores clicks. `button.isHidden` is false
    /// from the first `open` on (`hideInstantly` then `show`, and nothing hides it again), so
    /// `!button_disabled` is the confirm rule while the screen is up.
    pub button_disabled: bool,
    /// Not Java: the click injected at the current decision (see the module docs).
    pub click: Option<HandClick>,
}

impl Default for HandCardSelectScreen {
    fn default() -> Self {
        HandCardSelectScreen {
            num_cards_to_select: 0,
            selected: Vec::with_capacity(10),
            were_cards_retrieved: false,
            can_pick_zero: false,
            up_to: false,
            any_number: false,
            for_transform: false,
            for_upgrade: false,
            button_disabled: true,
            click: None,
        }
    }
}

/// `open(msg, amount, anyNumber, canPickZero, forTransform, forUpgrade, upTo)` (:537-563). The
/// other overloads are this one: `open(msg, amount, anyNumber, canPickZero)` (:573-595) runs
/// `prep()` and sets the same fields but leaves `forTransform`/`forUpgrade`/`upTo` at the `false`
/// `prep()` gives them (and shows the peek button only in COMBAT, display);
/// `open(msg, amount, anyNumber)` passes `canPickZero = false` (:597-599); the five- and six-argument
/// ones pass `false` for the flags they lack (:565-571). `selectionReason` and the message are
/// text.
pub fn open(
    g: &mut Game,
    amount: i32,
    any_number: bool,
    can_pick_zero: bool,
    for_transform: bool,
    for_upgrade: bool,
    up_to: bool,
) {
    prep(g);
    let s = &mut g.ui.hand_select;
    s.num_cards_to_select = amount;
    s.can_pick_zero = can_pick_zero;
    s.any_number = any_number;
    s.up_to = up_to;
    if can_pick_zero {
        // button.isDisabled = true; button.enable()
        s.button_disabled = false;
    } else {
        // button.isDisabled = false; button.disable()
        s.button_disabled = true;
    }
    s.for_transform = for_transform;
    s.for_upgrade = for_upgrade;
    // upgradePreviewCard, button hide/show, peekButton, updateMessage(): display
}

/// `prep()` (:719-749).
fn prep(g: &mut Game) {
    // resetControllerValues, the hand's unhover: input and display
    let s = &mut g.ui.hand_select;
    s.up_to = false;
    s.for_transform = false;
    s.for_upgrade = false;
    s.can_pick_zero = false;
    // topPanel.unhoverHitboxes(): display
    game_action_manager::clean_card_queue(g);
    // this.hand = player.hand
    abstract_player::release_card(g);
    // hoveredMonster = null; waitThenClose = false; waitToCloseTimer = 0: input / FAST_HAND_CONF
    let s = &mut g.ui.hand_select;
    s.selected.clear();
    // hoveredCard = null
    s.were_cards_retrieved = false;
    s.click = None;
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::HandSelect;
    // hand.stopGlowing(): display
    card_group::refresh_hand_layout(g);
    // showBlackScreen; numSelected = 0 (never read)
}

/// `update()` (:53-116) on the pass's click.
pub fn update(g: &mut Game) {
    // updateControllerInput(), peekButton.update(): controller mode and PeekButton, never on.
    let click = g.ui.hand_select.click.take();
    // updateHand() (:245-253): the hover checks are the mouse; startDraggingCardCheck and
    // hotkeyCheck select the hovered card, which is the pick input.
    if let Some(HandClick::Pick(i)) = click {
        select_hovered_card(g, i);
    }
    update_selected_cards(g);
    // :59-74 waitThenClose and :76-81 FAST_HAND_CONF: pinned off (V13).
    // button.update(): hover, sounds and slide-in (display).
    if click == Some(HandClick::Confirm) {
        // :84-114
        let s = &g.ui.hand_select;
        if s.can_pick_zero && s.selected.is_empty() {
            abstract_dungeon::close_current_screen(g);
            return;
        }
        if s.any_number || s.up_to {
            abstract_dungeon::close_current_screen(g);
            return;
        }
        if s.selected.len() as i32 == s.num_cards_to_select {
            abstract_dungeon::close_current_screen(g);
            let s = &g.ui.hand_select;
            if s.for_transform && s.selected.len() == 1 {
                // srcTransformCard / transformCard (:102-110): no in-combat transform is in scope.
                crate::content_missing(g, "HandCardSelectScreen forTransform (srcTransformCard)");
            }
        }
    }
}

/// `selectHoveredCard()` (:387-419) with `hoveredCard = hand[i]` (the hotkey path).
fn select_hovered_card(g: &mut Game, i: usize) {
    let c = g.player.hand[i];
    let (num, sel) = (
        g.ui.hand_select.num_cards_to_select,
        g.ui.hand_select.selected.len() as i32,
    );
    if num > sel {
        // sound: display
        card_group::remove_card(&mut g.player.hand, c);
        card_group::refresh_hand_layout(g);
        // setAngle: display
        g.ui.hand_select.selected.push(c);
        refresh_selected_cards(g);
        // hoveredCard = null; updateMessage(): text and the upgrade preview (display)
    } else if num == 1 && sel == 1 {
        // The swap: never offered (a pick is legal only while num > sel), ported for completeness.
        card_group::remove_card(&mut g.player.hand, c);
        g.ui.hand_select.selected.insert(0, c);
        refresh_selected_cards(g);
        let top = *g
            .ui
            .hand_select
            .selected
            .last()
            .expect("two selected cards");
        g.player.hand.push(top);
        g.ui.hand_select.selected.pop();
        refresh_selected_cards(g);
        card_group::refresh_hand_layout(g);
        // upgradePreviewCard: display
    }
    // moveCursorToNeutralPosition: input
}

/// `refreshSelectedCards()` (:255-352): the card positions are display; the confirm button's
/// enable logic is kept (it decides whether `confirm` is legal).
fn refresh_selected_cards(g: &mut Game) {
    let s = &mut g.ui.hand_select;
    let n = s.selected.len() as i32;
    if s.up_to || n == s.num_cards_to_select || (n > 1 && s.any_number && !s.can_pick_zero) {
        s.button_disabled = false;
    } else if n != s.num_cards_to_select && !s.any_number {
        s.button_disabled = true;
    } else if s.any_number && s.can_pick_zero {
        s.button_disabled = false;
    }
}

/// `updateSelectedCards()` (:430-478): the per-card motion and the deselect click are display
/// and an input neither engine offers; the empty-selection disable is kept.
fn update_selected_cards(g: &mut Game) {
    let s = &mut g.ui.hand_select;
    if s.selected.is_empty() && !s.can_pick_zero {
        s.button_disabled = true;
    }
}

/// `reopen()` (:533-535): `overlayMenu.showBlackScreen(0.75F)`, display only.
pub fn reopen(_g: &mut Game) {}

/// The inputs of a HAND_SELECT decision (protocol.md §7.2), as the oracle enumerates them: a pick
/// of every hand position below 10 while `numCardsToSelect > selectedCards.size()` (the hotkeys
/// reach ten cards), and `confirm` while the button is enabled.
pub fn legal(g: &Game, mut push: impl FnMut(HandClick)) {
    let s = &g.ui.hand_select;
    if s.num_cards_to_select > s.selected.len() as i32 {
        for i in 0..g.player.hand.len().min(10) {
            push(HandClick::Pick(i));
        }
    }
    if !s.button_disabled {
        push(HandClick::Confirm);
    }
}
