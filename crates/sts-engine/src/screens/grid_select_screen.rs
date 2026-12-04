//! Java: com/megacrit/cardcrawl/screens/select/GridCardSelectScreen.java — the grid select in
//! combat (DESIGN §4.10): `open` (the overloads combat content reaches) with `callOnOpen`, the
//! per-pass `update()` with its pick and confirm branches, and `reopen`. Scrolling, card
//! positions, hover, draw scales, glow, tips, the peek button and controller mode are display or
//! input.
//!
//! **Inputs.** A pick is a click on a grid card (the oracle hovers it and sets its `hb.clicked`,
//! DESIGN §9.1) and a confirm is the confirm button's click; `input::apply_input` stores the
//! click in [`GridSelectScreen::click`] and this screen's `update()` consumes it in the next
//! pass's screen stage. `room.update()` does not run under GRID (J:dungeons/AbstractDungeon.java:
//! 2192-2203), so the action that opened the grid resumes in the pass after the one that closes
//! it (DESIGN §4.10), and pending deaths freeze meanwhile (V4). There is no deselect (a click on a
//! selected card, :278-282): neither engine offers it.
//!
//! **The deck grids** (the campfire's Smith and Toke, Neow's and the shop's: DESIGN §4.10, §6):
//! `open` on a group over the master deck (`getUpgradableCards`, `getPurgeableCards`: the cards'
//! indices in `player.master_deck`, [`GridSelectScreen::deck_target`]), the upgrade, transform
//! and purge flows with their confirm step (`confirmScreenUp`, `cancelUpgrade`) and the overlay
//! cancel button (`skip`; its click is `ui::cancel_button`, consumed in the overlay stage). The
//! consumers poll `deck_selected` at their Java stage (DESIGN §4.10).
//!
//! **The confirmation grid** (`openConfirmationGrid`: Calling Bell's curse, Pandora's Box's
//! cards; track E): a group of new card objects no pile holds (arena cards,
//! [`GridSelectScreen::arena_target`]) shown with only the confirm button; its confirm obtains
//! every card of the group through a `FastCardObtainEffect` on `topLevelEffects`.
//!
//! **A pick among new cards out of combat** (The Library's twenty, M5): `open` on a group of new
//! card objects ([`open_arena`]); a pick puts the card in `selected` (by handle, as a pile
//! grid's) and the plain flow closes the grid; the event's `update()` consumes it.

use crate::actions::TICK;
use crate::cards::card_group::{self, Pile, pile};
use crate::cards::{CardRef, abstract_card};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::{CardColor, CurrentScreen};
use crate::helpers::card_library;
use crate::ui::{cancel_button, proceed_button};
use crate::vfx::{self, fast_card_obtain_effect};

/// A click on the screen, injected by `input::apply_input` and consumed by the next [`update`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridClick {
    /// A click on card `i` of `targetGroup`.
    Pick(usize),
    /// `confirmButton.hb.clicked`.
    Confirm,
    /// `overlayMenu.cancelButton.hb.clicked` (never shown in combat, see the module docs).
    Cancel,
}

/// `AbstractDungeon.gridSelectScreen`: the fields game logic reads. The initial values are the
/// field initialisers of a new screen (:40-65; `GridSelectConfirmButton` starts hidden and
/// disabled, J:ui/buttons/GridSelectConfirmButton.java:26-27).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridSelectScreen {
    /// `targetGroup` (:41): one of the player's piles, held by reference (`None` until the first
    /// `open`, or while the target is a master-deck group). The combat grids open on the discard
    /// and exhaust piles.
    pub target: Option<Pile>,
    /// `targetGroup` when it is a group over the master deck (`getUpgradableCards`,
    /// `getPurgeableCards`, `getGroupWithoutBottledCards`: a new `UNSPECIFIED` group of the same
    /// card objects): the cards' indices in `player.master_deck`, in group order. `None` while
    /// the target is a pile.
    pub deck_target: Option<Vec<usize>>,
    /// `targetGroup` when it is a group of new card objects no pile holds (the confirmation
    /// grid's `CardGroup`, built by Calling Bell's and Pandora's Box's `onEquip`; The Library's
    /// twenty cards, [`open_arena`]): the arena cards, in group order. `None` while the target is
    /// a pile or a master-deck group.
    pub arena_target: Option<Vec<CardRef>>,
    /// `targetGroup` when it is a new group of combat card objects that is no pile (`new
    /// CardGroup(UNSPECIFIED)`: SkillFromDeckToHandAction's and AttackFromDeckToHandAction's
    /// `tmp`, the draw pile's skills or attacks in `addToRandomSpot` order), in group order. Read
    /// only while [`Self::group_target`] is set; it keeps its capacity between grids (no
    /// allocation on the decision path).
    pub group: Vec<CardRef>,
    /// Whether `targetGroup` is [`Self::group`] (`target`, `deck_target` and `arena_target` are
    /// `None` then).
    pub group_target: bool,
    /// `selectedCards` (:40), in order.
    pub selected: Vec<CardRef>,
    /// `selectedCards` when the target is a master-deck group: indices in `player.master_deck`.
    pub deck_selected: Vec<usize>,
    /// `hoveredCard` while the confirm step is up (`confirmScreenUp`): the card the pick chose,
    /// added to `selectedCards` on confirm (:306-312); an index in `player.master_deck`.
    pub hovered_deck: Option<usize>,
    /// `numCards` (:44).
    pub num_cards: i32,
    /// `cardSelectAmount` (:45).
    pub card_select_amount: i32,
    /// `canCancel` (:49).
    pub can_cancel: bool,
    /// `forUpgrade`, `forTransform`, `forPurge` (:50-52).
    pub for_upgrade: bool,
    pub for_transform: bool,
    pub for_purge: bool,
    /// `confirmScreenUp`, `isJustForConfirming` (:53-54).
    pub confirm_screen_up: bool,
    pub is_just_for_confirming: bool,
    /// `anyNumber`, `forClarity` (:63-64).
    pub any_number: bool,
    pub for_clarity: bool,
    /// `confirmButton.isDisabled` and `confirmButton.isHidden`: whether `confirm` is legal.
    pub confirm_disabled: bool,
    pub confirm_hidden: bool,
    /// `ritualAnimTimer` (:59), the f32's bits: the transform preview's countdown, 0.0 in a new
    /// screen (:79) and never reset by `open` (the screen is one static object, J:dungeons/
    /// AbstractDungeon.java:207, which the oracle renews per episode as `Ui::default` does). It
    /// times the preview's redraws, and a CURSE preview's redraw draws `cardRng` (see
    /// [`update`]). Not dumped (format 1): a wrong value shows as an RNG divergence.
    pub ritual_anim_timer: u32,
    /// Not Java: the click injected at the current decision (see the module docs).
    pub click: Option<GridClick>,
}

impl Default for GridSelectScreen {
    fn default() -> Self {
        GridSelectScreen {
            target: None,
            deck_target: None,
            arena_target: None,
            // A pile's worth of cards, as `Scratch::cards` (the group is built there first).
            group: Vec::with_capacity(128),
            group_target: false,
            selected: Vec::with_capacity(8),
            deck_selected: Vec::new(),
            hovered_deck: None,
            num_cards: 0,
            card_select_amount: 0,
            can_cancel: true,
            for_upgrade: false,
            for_transform: false,
            for_purge: false,
            confirm_screen_up: false,
            is_just_for_confirming: false,
            any_number: false,
            for_clarity: false,
            confirm_disabled: true,
            confirm_hidden: true,
            ritual_anim_timer: 0.0f32.to_bits(),
            click: None,
        }
    }
}

/// `open(group, numCards, tipMsg, forUpgrade, forTransform, canCancel, forPurge)` (:491-514). The
/// shorter overloads pass `forTransform = false`, `canCancel = true`, `forPurge = false`
/// (:516-522). The tip is text; the peek button and the scroll bounds are display.
pub fn open(
    g: &mut Game,
    group: Pile,
    num_cards: i32,
    for_upgrade: bool,
    for_transform: bool,
    can_cancel: bool,
    for_purge: bool,
) {
    g.ui.grid.target = Some(group);
    g.ui.grid.deck_target = None;
    g.ui.grid.arena_target = None;
    g.ui.grid.group_target = false;
    open_rest(
        g,
        num_cards,
        for_upgrade,
        for_transform,
        can_cancel,
        for_purge,
    );
}

/// `open(group, numCards, tipMsg, forUpgrade, forTransform, canCancel, forPurge)` (:491-514) on
/// a group over the master deck (`group`: indices in `player.master_deck`, in the group's order).
pub fn open_master_deck(
    g: &mut Game,
    group: Vec<usize>,
    num_cards: i32,
    for_upgrade: bool,
    for_transform: bool,
    can_cancel: bool,
    for_purge: bool,
) {
    g.ui.grid.target = None;
    g.ui.grid.deck_target = Some(group);
    g.ui.grid.arena_target = None;
    g.ui.grid.group_target = false;
    open_rest(
        g,
        num_cards,
        for_upgrade,
        for_transform,
        can_cancel,
        for_purge,
    );
}

/// `open(group, numCards, tipMsg, forUpgrade, forTransform, canCancel, forPurge)` (:491-514) on
/// a new group of card objects no pile holds, out of combat (The Library's `group`: `cards`, new
/// arena cards in the group's order, [`GridSelectScreen::arena_target`]); a pick selects by
/// handle (`selected`). The decision is DECK_SELECT (out of combat), as the confirmation grid's.
pub fn open_arena(
    g: &mut Game,
    cards: Vec<CardRef>,
    num_cards: i32,
    for_upgrade: bool,
    for_transform: bool,
    can_cancel: bool,
    for_purge: bool,
) {
    g.ui.grid.target = None;
    g.ui.grid.deck_target = None;
    g.ui.grid.arena_target = Some(cards);
    g.ui.grid.group_target = false;
    open_rest(
        g,
        num_cards,
        for_upgrade,
        for_transform,
        can_cancel,
        for_purge,
    );
}

/// `open(group, numCards, tipMsg, forUpgrade, forTransform, canCancel, forPurge)` (:491-514) on
/// a new group of combat card objects (`cards`, in the group's order; [`GridSelectScreen::group`]).
pub fn open_group(
    g: &mut Game,
    cards: &[CardRef],
    num_cards: i32,
    for_upgrade: bool,
    for_transform: bool,
    can_cancel: bool,
    for_purge: bool,
) {
    g.ui.grid.target = None;
    g.ui.grid.deck_target = None;
    g.ui.grid.arena_target = None;
    g.ui.grid.group.clear();
    g.ui.grid.group.extend_from_slice(cards);
    g.ui.grid.group_target = true;
    open_rest(
        g,
        num_cards,
        for_upgrade,
        for_transform,
        can_cancel,
        for_purge,
    );
}

/// `open`'s body after `this.targetGroup = group` (:493-513).
fn open_rest(
    g: &mut Game,
    num_cards: i32,
    for_upgrade: bool,
    for_transform: bool,
    can_cancel: bool,
    for_purge: bool,
) {
    call_on_open(g);
    let s = &mut g.ui.grid;
    s.for_upgrade = for_upgrade;
    s.for_transform = for_transform;
    s.can_cancel = can_cancel;
    s.for_purge = for_purge;
    s.num_cards = num_cards;
    let prev_shop = g.ui.previous_screen == Some(CurrentScreen::Shop);
    if (for_upgrade || for_transform || for_purge || prev_shop) && can_cancel {
        cancel_button::show(g); // overlayMenu.cancelButton.show(TEXT[1])
    }
    if !can_cancel {
        cancel_button::hide(g);
    }
    // phase == COMBAT: peekButton.hideInstantly(); show(): display. calculateScrollBounds():
    // display.
}

/// `openConfirmationGrid(group, tipMsg)` (:524-537): `targetGroup = group` (`cards`: new arena
/// cards in the group's order), `callOnOpen()`, `isJustForConfirming = true`, the overlay cancel
/// button hidden at once, the confirm button shown and enabled, `canCancel = false`. The tip, the
/// button's text and the banner are display.
pub fn open_confirmation_grid(g: &mut Game, cards: Vec<CardRef>) {
    g.ui.grid.target = None;
    g.ui.grid.deck_target = None;
    g.ui.grid.arena_target = Some(cards);
    g.ui.grid.group_target = false;
    call_on_open(g);
    g.ui.grid.is_just_for_confirming = true;
    cancel_button::hide_instantly(g);
    let s = &mut g.ui.grid;
    s.confirm_hidden = false; // confirmButton.show(); updateText(TEXT[0]): text
    s.confirm_disabled = false;
    s.can_cancel = false;
    // group.size() <= 5 → dynamicBanner.appear(tipMsg): display
}

/// The number of cards in `targetGroup`.
fn target_len(g: &Game) -> usize {
    if g.ui.grid.group_target {
        return g.ui.grid.group.len();
    }
    match (
        &g.ui.grid.target,
        &g.ui.grid.deck_target,
        &g.ui.grid.arena_target,
    ) {
        (Some(p), _, _) => pile(g, *p).len(),
        (None, Some(d), _) => d.len(),
        (None, None, Some(a)) => a.len(),
        (None, None, None) => 0,
    }
}

/// `open(group, numCards, anyNumber, msg)` (:481-489): `canCancel`, then any number of cards up
/// to `numCards` (confirm enabled) or exactly one for clarity (confirm enabled once one is picked).
pub fn open_any_number(g: &mut Game, group: Pile, num_cards: i32, any_number: bool) {
    open(g, group, num_cards, false, false, true, false);
    let s = &mut g.ui.grid;
    s.any_number = any_number;
    s.for_clarity = !any_number;
    // confirmButton.hideInstantly(); show(); updateText
    s.confirm_hidden = false;
    s.confirm_disabled = !any_number;
}

/// `open(group, numCards, anyNumber, msg)` (:481-489) on a new group of combat card objects
/// (`cards`, in the group's order; [`GridSelectScreen::group`]): ScryAction's `tmpGroup`, the
/// draw pile's top cards (J:actions/utility/ScryAction.java:44-55). The body is
/// [`open_any_number`]'s.
pub fn open_group_any_number(g: &mut Game, cards: &[CardRef], num_cards: i32, any_number: bool) {
    open_group(g, cards, num_cards, false, false, true, false);
    let s = &mut g.ui.grid;
    s.any_number = any_number;
    s.for_clarity = !any_number;
    // confirmButton.hideInstantly(); show(); updateText
    s.confirm_hidden = false;
    s.confirm_disabled = !any_number;
}

/// `callOnOpen()` (:539-573).
fn call_on_open(g: &mut Game) {
    let s = &mut g.ui.grid;
    s.any_number = false;
    s.for_clarity = false;
    s.can_cancel = false;
    s.for_upgrade = false;
    s.for_transform = false;
    s.for_purge = false;
    s.confirm_screen_up = false;
    s.is_just_for_confirming = false;
    // :553 overlayMenu.proceedButton.hide(): its `isHidden` is the legality of `confirm` out of
    // combat (in combat it is always hidden). controllerCard, hoveredCard: input.
    proceed_button::hide(g);
    let s = &mut g.ui.grid;
    s.selected.clear();
    s.deck_selected.clear();
    s.hovered_deck = None;
    // topPanel.unhoverHitboxes(): display
    s.card_select_amount = 0;
    // currentDiffY, grabStartY, grabbedScreen, hideCards(): scrolling and positions
    s.click = None;
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::Grid;
    // showBlackScreen, peekButton, drawStartY: display
    g.ui.grid.confirm_hidden = true; // confirmButton.hideInstantly()
}

/// `update()` (:100-324) on the pass's click.
pub fn update(g: &mut Game) {
    // updateControllerInput(), updatePeekButton(): controller mode and PeekButton, never on.
    // The scroll bar and updateScrolling(): display.
    let click = g.ui.grid.click.take();
    // A cancel is the overlay cancel button's click (`ui::cancel_button`, the overlay stage).
    debug_assert!(
        click != Some(GridClick::Cancel),
        "a grid cancel is the overlay button's"
    );
    let s = &mut g.ui.grid;
    if s.for_clarity {
        // :121-127
        s.confirm_disabled = s.selected.is_empty() && s.deck_selected.is_empty();
    }
    // confirmButton.update(): display (a click reaches hb.clicked only while it is enabled).
    if s.is_just_for_confirming {
        // :130-144, the confirmation grid (Calling Bell, Pandora's Box): on the confirm button's
        // click (`CInputActionSet.topPanel` is controller input) the cancel button hidden, the
        // banner (display), `confirmScreenUp = false`, a `FastCardObtainEffect` per card of the
        // group on `topLevelEffects`, then `closeCurrentScreen()`.
        if click == Some(GridClick::Confirm) {
            cancel_button::hide(g);
            g.ui.grid.confirm_screen_up = false;
            let cards =
                g.ui.grid
                    .arena_target
                    .clone()
                    .expect("a confirmation grid holds its group");
            for c in cards {
                let e = fast_card_obtain_effect::new(g, c);
                vfx::add_to_top_level(g, e);
            }
            abstract_dungeon::close_current_screen(g);
        }
    } else if (s.any_number || s.for_clarity) && click == Some(GridClick::Confirm) {
        // :145-147
        abstract_dungeon::close_current_screen(g);
    } else if !s.confirm_screen_up {
        // :149-285. updateCardPositionsAndHoverLogic(): positions; the clicked card is the
        // hovered one.
        if let Some(GridClick::Pick(i)) = click {
            pick(g, i);
        }
    } else {
        // :286-313, the upgrade/transform/purge confirm step.
        if g.ui.grid.for_transform {
            ritual_anim(g);
        }
        // forUpgrade: upgradePreviewCard.update(); the preview's and hoveredCard's draw scales
        // and update(): display.
        if click == Some(GridClick::Confirm) {
            cancel_button::hide(g);
            let s = &mut g.ui.grid;
            s.confirm_screen_up = false;
            let hovered = s
                .hovered_deck
                .expect("the confirm step holds the picked card");
            s.deck_selected.push(hovered);
            abstract_dungeon::close_current_screen(g);
        }
    }
}

/// The transform preview's redraw (:287-293), every pass of the confirm step, before the confirm
/// click is read: `ritualAnimTimer -= Gdx.graphics.getDeltaTime()` (the harness tick, `TICK`)
/// and, below zero, `upgradePreviewCard = returnTrulyRandomCardFromAvailable(upgradePreviewCard)
/// .makeCopy()` and `ritualAnimTimer = 0.1F`. That overload passes `new Random()`
/// (J:dungeons/AbstractDungeon.java:1094-1096), unseeded for a red or colorless preview (the
/// card itself is display), but a CURSE preview takes the method's CURSE branch,
/// `CardLibrary.getCurse()` on `cardRng` (:1069-1070; J:helpers/CardLibrary.java:1028-1041):
/// one seeded draw per redraw. The preview starts as a copy of the picked card (:191) and each
/// redraw keeps its color class (a curse for a curse), so the picked card decides. From 0.0 the
/// timer redraws on the first pass, waits one (0.1F − TICK > 0), redraws on the third, and so
/// on; the decision follows the pick's pass, so a confirm (or a cancel, read in the overlay stage
/// after this) is the step's one pass of the countdown.
fn ritual_anim(g: &mut Game) {
    let mut t = f32::from_bits(g.ui.grid.ritual_anim_timer) - TICK;
    if t < 0.0 {
        let picked =
            g.ui.grid
                .hovered_deck
                .expect("the confirm step holds the picked card");
        if abstract_card::color(g.player.master_deck[picked].id) == CardColor::Curse {
            card_library::get_curse(g);
        }
        // the preview's makeCopy(): display (a card object nothing holds)
        t = 0.1;
    }
    g.ui.grid.ritual_anim_timer = t.to_bits();
}

/// `cancelUpgrade()` (:679-714): the confirm step cancelled (the overlay cancel button): the
/// selection count reset, the confirm button hidden and disabled, the hovered and preview cards
/// dropped, and the cancel button shown again for a cancellable deck grid. Card positions are
/// display.
pub fn cancel_upgrade(g: &mut Game) {
    let s = &mut g.ui.grid;
    s.card_select_amount = 0;
    s.confirm_screen_up = false;
    s.confirm_hidden = true;
    s.confirm_disabled = true;
    s.hovered_deck = None;
    // upgradePreviewCard = null; controller: display
    let prev_shop = g.ui.previous_screen == Some(CurrentScreen::Shop);
    if (s.for_upgrade || s.for_transform || s.for_purge || prev_shop) && s.can_cancel {
        cancel_button::show(g);
    }
}

/// A click on card `i` of the grid (:155-284): `hoveredCard` is that card.
fn pick(g: &mut Game, i: usize) {
    if g.ui.grid.arena_target.is_some() {
        pick_arena(g, i);
        return;
    }
    if g.ui.grid.target.is_none() && !g.ui.grid.group_target {
        pick_deck(g, i);
        return;
    }
    // A combat card group: one of the player's piles, or a group that is none (`None` here).
    let target = g.ui.grid.target;
    let (c, target_len) = match target {
        Some(t) => (pile(g, t)[i], pile(g, t).len() as i32),
        None => (g.ui.grid.group[i], g.ui.grid.group.len() as i32),
    };
    if !g.ui.grid.selected.contains(&c) {
        let s = &mut g.ui.grid;
        if s.for_clarity && !s.selected.is_empty() {
            // selectedCards.get(0).stopGlowing() (display)
            s.selected.clear();
            s.card_select_amount -= 1;
        }
        s.selected.push(c);
        // beginGlowing, draw scales, sound: display
        s.card_select_amount += 1;
        if s.num_cards == s.card_select_amount {
            if s.for_upgrade || s.for_transform || s.for_purge {
                // :171-230: the deck flows open on the master deck, never on a combat pile.
                crate::content_missing(g, "GridCardSelectScreen upgrade/transform/purge on a pile");
                return;
            }
            if !s.any_number {
                // :232-253
                close_after_pick(g, target);
                return;
            }
            if s.card_select_amount < target_len && s.any_number {
                // :256-276
                close_after_pick(g, target);
            }
        }
    } else {
        // :278-282, the deselect: never offered (a pick is legal only for unselected cards).
        let s = &mut g.ui.grid;
        s.selected.retain(|&x| x != c);
        s.card_select_amount -= 1;
    }
}

/// `pick` on a master-deck group (:155-284): the upgrade and transform flows open the confirm
/// step on the picked card (:171-196); the purge of one card does too (:198-222: a purge of
/// several closes at once); the plain flows close as a pile grid's would (the discard-pile
/// teleport does not apply).
fn pick_deck(g: &mut Game, i: usize) {
    let c = g.ui.grid.deck_target.as_ref().expect("a deck grid")[i];
    let target_len = target_len(g) as i32;
    let s = &mut g.ui.grid;
    if !s.deck_selected.contains(&c) {
        if s.for_clarity && !s.deck_selected.is_empty() {
            s.deck_selected.clear();
            s.card_select_amount -= 1;
        }
        s.deck_selected.push(c);
        s.card_select_amount += 1;
        if s.num_cards == s.card_select_amount {
            if s.for_upgrade || s.for_transform {
                // :171-196 untip, confirmScreenUp, the preview copy (display), stopGlowing,
                // selectedCards.clear(), the cancel and confirm buttons, the tip text.
                s.confirm_screen_up = true;
                s.hovered_deck = Some(c);
                s.deck_selected.clear();
                cancel_button::show(g);
                g.ui.grid.confirm_hidden = false;
                g.ui.grid.confirm_disabled = false;
                return;
            }
            if s.for_purge {
                if s.num_cards == 1 {
                    // :199-213 the card centred (display), confirmScreenUp, selectedCards.clear(),
                    // the confirm button, the tip, the cancel button.
                    s.confirm_screen_up = true;
                    s.hovered_deck = Some(c);
                    s.deck_selected.clear();
                    s.confirm_hidden = false;
                    s.confirm_disabled = false;
                    cancel_button::show(g);
                } else {
                    abstract_dungeon::close_current_screen(g);
                }
                // stopGlowing: display
                return;
            }
            if !s.any_number {
                // :232-253: closeCurrentScreen; the cancel button hidden unless the shop is up
                // (`screen != SHOP` after the close: the shop reopens as the previous screen).
                abstract_dungeon::close_current_screen(g);
                if g.ui.screen != CurrentScreen::Shop {
                    cancel_button::hide(g);
                } else {
                    cancel_button::show(g); // cancelButton.show(TEXT[3])
                }
                return;
            }
            if s.card_select_amount < target_len && s.any_number {
                // :256-276
                abstract_dungeon::close_current_screen(g);
                if g.ui.screen != CurrentScreen::Shop {
                    cancel_button::hide(g);
                } else {
                    cancel_button::show(g);
                }
            }
        }
    } else {
        // :278-282, the deselect: never offered.
        s.deck_selected.retain(|&x| x != c);
        s.card_select_amount -= 1;
    }
}

/// `pick` on a group of new card objects out of combat ([`open_arena`]; :155-284): the card
/// joins `selected` by handle; with `numCards` reached the plain flows close the grid as
/// `pick_deck`'s do (:232-276: `closeCurrentScreen`, the cancel button hidden unless the shop is
/// up; the group is UNSPECIFIED, no discard teleport). The upgrade, transform and purge flows
/// open on the master deck only.
fn pick_arena(g: &mut Game, i: usize) {
    let c = g.ui.grid.arena_target.as_ref().expect("an arena grid")[i];
    let target_len = target_len(g) as i32;
    let s = &mut g.ui.grid;
    if s.selected.contains(&c) {
        // :278-282, the deselect: never offered.
        s.selected.retain(|&x| x != c);
        s.card_select_amount -= 1;
        return;
    }
    if s.for_clarity && !s.selected.is_empty() {
        s.selected.clear();
        s.card_select_amount -= 1;
    }
    s.selected.push(c);
    s.card_select_amount += 1;
    if s.num_cards != s.card_select_amount {
        return;
    }
    if s.for_upgrade || s.for_transform || s.for_purge {
        crate::content_missing(
            g,
            "GridCardSelectScreen upgrade/transform/purge on new cards",
        );
        return;
    }
    if !s.any_number || s.card_select_amount < target_len {
        // :232-253 and :256-276
        abstract_dungeon::close_current_screen(g);
        if g.ui.screen != CurrentScreen::Shop {
            cancel_button::hide(g);
        } else {
            cancel_button::show(g); // cancelButton.show(TEXT[3])
        }
    }
}

/// The close after the last pick (:233-252, :257-275); `target` is `None` for a group that is
/// no pile (its type is UNSPECIFIED, not DISCARD_PILE).
fn close_after_pick(g: &mut Game, target: Option<Pile>) {
    abstract_dungeon::close_current_screen(g);
    // overlayMenu.cancelButton.hide() (not in the SHOP): hidden in combat already. The selected
    // cards' stopGlowing: display.
    if target == Some(Pile::Discard) {
        // A for-each over targetGroup: draw scales, then teleportToDiscardPile() (positions, then
        // onMoveToDiscard(), J:cards/AbstractCard.java:2601-2612), then lighten (display).
        let mut i = 0;
        while i < g.player.discard.len() {
            let cme_len = g.player.discard.len();
            let c = g.player.discard[i];
            abstract_card::on_move_to_discard(g, c);
            i += 1;
            crate::cme_guard!(cme_len, g.player.discard.len(), i);
        }
    }
}

/// `reopen()` (:575-591): `isScreenUp = true`, `screen = GRID`. The black screen, the cards'
/// draw scales and the scroll bar are display; the cancel button is shown again only when
/// `cancelWasOn` (set by `hide()`, which only the top panel's deck, map and settings buttons
/// call: input), so never here.
pub fn reopen(g: &mut Game) {
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::Grid;
    // cancelWasOn && !isJustForConfirming && canCancel → cancelButton.show(cancelText): `hide()`
    // (:593-598) records the button only when it was shown, which no in-scope reopen path does
    // with a cancellable grid (the combat grids never show it; the master-deck grids reopen only
    // over a relic's screen, track E).
}

/// The inputs of a GRID_SELECT decision (protocol.md §7.2), as the oracle enumerates them
/// (`Decisions.grid`): in the confirm step or a confirmation grid only `confirm` (button shown and
/// enabled); otherwise a pick of every unselected grid card, and `confirm` for an any-number or
/// clarity grid whose button is shown and enabled; `skip` whenever the overlay cancel button is
/// shown (the deck grids; no combat grid shows it).
pub fn legal(g: &Game, mut push: impl FnMut(GridClick)) {
    let s = &g.ui.grid;
    let confirm = !s.confirm_hidden && !s.confirm_disabled;
    if s.confirm_screen_up || s.is_just_for_confirming {
        if confirm {
            push(GridClick::Confirm);
        }
    } else {
        if let Some(t) = s.target {
            for (i, c) in card_group::pile(g, t).iter().enumerate() {
                if !s.selected.contains(c) {
                    push(GridClick::Pick(i));
                }
            }
        } else if s.group_target {
            for (i, c) in s.group.iter().enumerate() {
                if !s.selected.contains(c) {
                    push(GridClick::Pick(i));
                }
            }
        } else if let Some(a) = &s.arena_target {
            for (i, c) in a.iter().enumerate() {
                if !s.selected.contains(c) {
                    push(GridClick::Pick(i));
                }
            }
        } else if let Some(d) = &s.deck_target {
            for (i, c) in d.iter().enumerate() {
                if !s.deck_selected.contains(c) {
                    push(GridClick::Pick(i));
                }
            }
        }
        if (s.any_number || s.for_clarity) && confirm {
            push(GridClick::Confirm);
        }
    }
    if !g.ui.cancel_button.hidden {
        push(GridClick::Cancel);
    }
}
