//! Java: com/megacrit/cardcrawl/screens/CardRewardScreen.java and ui/buttons/SkipCardButton.java
//! — the card reward screen: in combat a choice of one of N cards (`customCombatOpen`, the
//! CARD_CHOICE decision), out of combat a card reward's pick (`open(cards, rItem, header)`, the
//! CARD_REWARD decision; DESIGN §4.10, §6 item 5): the per-pass `update()` with the skip button's
//! click (its `update()`), the Singing Bowl button's click and the card pick (`cardSelectUpdate`
//! → `acquireCard` → `FastCardObtainEffect`, `takeReward`), `reopen`, `onClose`, and what
//! `closeCurrentScreen` and `openPreviousScreen` read (`rItem`).
//!
//! **Inputs.** A pick is a click on a reward card (the oracle lays the cards out, hovers one and
//! sets its `hb.clicked`, DESIGN §9.1), a skip is the skip button's click
//! (J:ui/buttons/SkipCardButton.java:42-72) and `opt 0` the Singing Bowl button's;
//! `input::apply_input` stores the click in [`CardRewardScreen::click`] and this screen's
//! `update()` consumes it in the next pass's screen stage. `room.update()` does not run under
//! CARD_REWARD (J:dungeons/AbstractDungeon.java:2198-2203), so in combat the action that opened
//! the screen resumes in the pass after the one that closes it (DESIGN §4.10), and pending deaths
//! freeze meanwhile (V4).
//!
//! **The openers.** Combat opens the screen only through `customCombatOpen` (CodexAction,
//! DiscoveryAction, Toolbox's ChooseOneColorless); a reward's claim through `open(cards, rItem,
//! header)`. `discoveryOpen()`, `discoveryOpen(type)`, `codexOpen()` and `chooseOneColorless()`
//! have no caller in the game; `chooseOneOpen` is the Watcher's ChooseOneAction (Wish, the
//! Stance Potion): its pick calls the option card's `onChoseThisOption()` and adds an
//! `ExhaustCardEffect` on the option card (a DEFERRED effect, R-FX). `draftOpen`,
//! `carveRealityOpen` and `foreignInfluenceOpen` are not ported; a pick in draft mode stops the
//! episode with `content_missing`.
//!
//! **Display, input and profile, not ported:** the touch-screen confirm (`Settings.isTouchScreen`
//! is off), the peek button (`PeekButton.isPeeking` is never set), controller mode, scrolling,
//! card positions and hover, the header and banner, the black screen, Twitch votes, the metrics
//! (`recordMetrics`, `closeFromBowlButton`), `UnlockTracker.markCardAsSeen` and the POWER_TIP
//! (pinned seen, data/profile).

use crate::cards::{CardRef, abstract_card};
use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::{CurrentScreen, RoomPhase};
use crate::generated::ids::RelicId;
use crate::ui::{proceed_button, singing_bowl_button};
use crate::vfx::{self, Effect, fast_card_obtain_effect};

/// A click on the screen, injected by `input::apply_input` and consumed by the next [`update`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewardClick {
    /// A click on card `i` of `rewardGroup` (`hoveredCard.hb.clicked`).
    Pick(usize),
    /// `skipButton.hb.clicked`.
    Skip,
    /// `bowlButton.hb.clicked` (the oracle's `opt 0`, out of combat).
    Bowl,
}

/// `AbstractDungeon.cardRewardScreen`: the fields game logic reads. The initial values are the
/// field initialisers of a new screen object (:46-79; a new `SkipCardButton` is hidden,
/// J:ui/buttons/SkipCardButton.java:29, and not `screenDisabled`, :32; a new `SingingBowlButton`
/// is hidden, J:ui/buttons/SingingBowlButton.java:30).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardRewardScreen {
    /// `rewardGroup` (:46), in order (null until the first open: empty here).
    pub reward_group: Vec<CardRef>,
    /// `discoveryCard` (:47): the card a discovery-mode pick chose, read by the action that
    /// opened the screen once it resumes.
    pub discovery_card: Option<CardRef>,
    /// `rItem` (:51): the combat reward screen's item the screen was opened from, as its index in
    /// `combatRewardScreen.rewards` at the open (the list does not change while this screen is
    /// up); `None` in combat. Java keeps the reference after `takeReward` removed the item; so
    /// does the index (its only later reader is `reopen`'s non-null test).
    pub r_item: Option<usize>,
    /// `draft`, `discovery`, `chooseOne`, `skippable` (:52-55). `discovery` is `discovery_mode`
    /// here: the Discovery card's class module is `cards::colorless::discovery`, and the
    /// leaf-reference lint counts every occurrence of a leaf's name in core code.
    pub draft: bool,
    pub discovery_mode: bool,
    pub choose_one: bool,
    pub skippable: bool,
    /// `codex` (:76, deprecated): set only by `codexOpen`, which nothing calls; a codex-mode pick
    /// writes `codexCard`, which nothing reads.
    pub codex: bool,
    /// `skipButton.isHidden` (J:ui/buttons/SkipCardButton.java:29): whether `skip` is legal.
    pub skip_hidden: bool,
    /// `skipButton.screenDisabled` (J:ui/buttons/SkipCardButton.java:32): set by `reopen`, it
    /// makes the button ignore its click for one update.
    pub skip_screen_disabled: bool,
    /// `bowlButton.isHidden` (J:ui/buttons/SingingBowlButton.java:30): whether the Singing Bowl
    /// option (`opt 0`) is legal; shown by `open` and `reopen` while Singing Bowl is held.
    pub bowl_hidden: bool,
    /// Not Java: the click injected at the current decision (see the module docs).
    pub click: Option<RewardClick>,
}

impl Default for CardRewardScreen {
    fn default() -> Self {
        CardRewardScreen {
            reward_group: Vec::with_capacity(4),
            discovery_card: None,
            r_item: None,
            draft: false,
            discovery_mode: false,
            choose_one: false,
            skippable: false,
            codex: false,
            skip_hidden: true,
            skip_screen_disabled: false,
            bowl_hidden: true,
            click: None,
        }
    }
}

/// `customCombatOpen(choices, text, skippable)` (:558-590): the reward cards `choices` (cards no
/// pile holds, made by the opener) as a discovery-mode screen, with the skip button shown when
/// `skippable`. The header is text; the confirm and peek buttons, the banner, the black screen,
/// `placeCards` and `markCardAsSeen` are display or profile.
pub fn custom_combat_open(g: &mut Game, choices: &[CardRef], skippable: bool) {
    let s = &mut g.ui.card_reward;
    // confirmButton.hideInstantly(), touchCard = null: touch-screen input
    s.r_item = None;
    s.codex = false;
    s.discovery_mode = true;
    s.choose_one = false;
    s.discovery_card = None;
    s.draft = false;
    // codexCard = null: never read; header: text; peekButton: display
    s.skippable = skippable;
    // skipButton.show() / hide()
    s.skip_hidden = !skippable;
    // bowlButton.hide(); topPanel.unhoverHitboxes(): display
    s.bowl_hidden = true;
    s.reward_group.clear();
    s.reward_group.extend_from_slice(choices);
    s.click = None;
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::CardReward;
    // dynamicBanner, showBlackScreen, placeCards, markCardAsSeen: display and profile
}

/// `chooseOneOpen(choices)` (:592-615): the option cards `choices` (cards no pile holds, made by
/// the opener) as a choose-one screen: not skippable, the skip and bowl buttons hidden. The
/// header, the peek button, the banner, the black screen, `placeCards` and `markCardAsSeen` are
/// display or profile.
pub fn choose_one_open(g: &mut Game, choices: &[CardRef]) {
    let s = &mut g.ui.card_reward;
    s.r_item = None;
    s.codex = false;
    s.discovery_mode = false;
    s.choose_one = true;
    s.discovery_card = None;
    s.draft = false;
    // codexCard = null: never read; header = TEXT[6]: text; peekButton: display
    s.bowl_hidden = true; // bowlButton.hide()
    s.skippable = false;
    s.skip_hidden = true; // skipButton.hide()
    // topPanel.unhoverHitboxes(): display
    s.reward_group.clear();
    s.reward_group.extend_from_slice(choices);
    s.click = None;
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::CardReward;
    // dynamicBanner, showBlackScreen, placeCards, markCardAsSeen: display and profile
}

/// `open(cards, rItem, header)` (:507-556), a reward's claim: not a codex, discovery, choose-one
/// or draft screen; `rItem` the item; `skippable`; with Singing Bowl the skip and bowl buttons
/// shown, else the skip button alone; the cards; the screen up; Proceed hidden. The confirm and
/// peek buttons, the header and banner, the black screen, `placeCards`, `markCardAsSeen`, the
/// POWER_TIP (pinned seen) and the Twitch vote are display, profile or off.
pub fn open(g: &mut Game, cards: &[CardRef], r_item: Option<usize>) {
    let has_bowl = abstract_player::has_relic(g, RelicId::SingingBowl);
    let s = &mut g.ui.card_reward;
    // peekButton.hideInstantly(), confirmButton.hideInstantly(), touchCard = null: display
    s.codex = false;
    s.discovery_mode = false;
    s.choose_one = false;
    s.draft = false;
    s.r_item = r_item;
    s.skippable = true;
    if has_bowl {
        s.skip_hidden = false; // skipButton.show(true)
        s.bowl_hidden = false; // bowlButton.show(rItem)
    } else {
        s.skip_hidden = false; // skipButton.show()
        s.bowl_hidden = true; // bowlButton.hide()
    }
    // topPanel.unhoverHitboxes(): display
    s.reward_group.clear();
    s.reward_group.extend_from_slice(cards);
    s.click = None;
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::CardReward;
    // header, dynamicBanner.appear(header): display
    proceed_button::hide(g);
    // showBlackScreen, placeCards, markCardAsSeen, the POWER_TIP ftue, mayVote: display, profile
}

/// `update()` (:88-135) on the pass's click: the skip button's `update()` (its click closes the
/// screen), the Singing Bowl button's `update()` (its click takes the +2 Max HP), then
/// `cardSelectUpdate()` (a clicked card is picked).
pub fn update(g: &mut Game) {
    // The touch-screen confirm (:89-121): Settings.isTouchScreen is off. peekButton.update():
    // display (PeekButton.isPeeking is never set).
    let click = g.ui.card_reward.click.take();
    // skipButton.update() (J:ui/buttons/SkipCardButton.java:42-72): hover, sounds and the
    // button's slide are display.
    if !g.ui.card_reward.skip_hidden {
        if click == Some(RewardClick::Skip) {
            if g.ui.card_reward.skip_screen_disabled {
                // hb.clicked stays set: the next update consumes it.
                g.ui.card_reward.click = Some(RewardClick::Skip);
            } else {
                // hb.clicked = false
                abstract_dungeon::close_current_screen(g);
            }
        }
        g.ui.card_reward.skip_screen_disabled = false;
    }
    // bowlButton.update() (J:ui/buttons/SingingBowlButton.java:42-71): the click while shown.
    if !g.ui.card_reward.bowl_hidden && click == Some(RewardClick::Bowl) {
        singing_bowl_button::click(g);
    }
    // updateControllerInput(), the scroll bar and updateScrolling(): controller mode and display.
    // cardSelectUpdate() (:205-272): the cards' update() and hover are display; the clicked card
    // is the hovered one.
    if let Some(RewardClick::Pick(i)) = click {
        pick(g, i);
    }
}

/// A click on card `i` of the reward group (:231-258, not touch screen): `hoveredCard` is that
/// card.
fn pick(g: &mut Game, i: usize) {
    let c = g.ui.card_reward.reward_group[i];
    let s = &mut g.ui.card_reward;
    // hoveredCard.hb.clicked = false
    s.skip_hidden = true; // skipButton.hide()
    s.bowl_hidden = true; // bowlButton.hide()
    if s.codex {
        // codexCard = hoveredCard: never read.
    } else if s.discovery_mode {
        s.discovery_card = Some(c);
    } else if s.choose_one {
        // :242-244: the option card's hook, then `effectList.add(new
        // ExhaustCardEffect(hoveredCard))`. The effect is DEFERRED under R-FX (its completion
        // is `c.resetAttributes()`, `vfx::card_manip::exhaust_card_effect`): the canonical state
        // holds it until its release, so a terminal reached in the pick's own step (a Beat of
        // Death kill) shows it, ahead of Wish's own exhaust effect (its `UseCardAction`).
        abstract_card::on_chose_this_option(g, c);
        vfx::add_to_effect_list(g, Effect::ExhaustCard { c });
    } else {
        acquire_card(g, c);
    }
    take_reward(g);
    if g.ui.card_reward.draft {
        // draftOpen() while draftCount < 15: the Draft mod (out of scope).
        crate::content_missing(g, "CardRewardScreen draft (draftOpen)");
        return;
    }
    abstract_dungeon::close_current_screen(g);
    // draftCount = 0: read only in draft mode.
}

/// `acquireCard(hoveredCard)` (:274-278): `recordMetrics` (metrics), `justClickedLeft = false`
/// (input), then a `FastCardObtainEffect` on the card into `effectsQueue` (done when Omamori
/// negated a curse: it never completes).
fn acquire_card(g: &mut Game, c: CardRef) {
    let e = fast_card_obtain_effect::new(g, c);
    g.fx.queue.push(e);
}

/// `takeReward()` (:310-319): with an `rItem`, it leaves the combat reward screen's list,
/// `positionRewards()`, and when the list is now empty `hasTakenAll = true` and Proceed is shown
/// (a labelled screen had it hidden).
fn take_reward(g: &mut Game) {
    if let Some(idx) = g.ui.card_reward.r_item
        && idx < g.ui.combat_reward.rewards.len()
    {
        g.ui.combat_reward.rewards.remove(idx);
        crate::screens::combat_reward_screen::position_rewards(g);
        if g.ui.combat_reward.rewards.is_empty() {
            g.ui.combat_reward.has_taken_all = true;
            proceed_button::show(g);
        }
    }
}

/// `closeFromBowlButton()` (:716-718): `recordMetrics("Singing Bowl")`, metrics.
pub fn close_from_bowl_button(_g: &mut Game) {}

/// `reopen()` (:468-505): `screen = CARD_REWARD`; on a reward screen (not draft, codex, discovery
/// or choose-one) with Singing Bowl the skip button follows `skippable` and the bowl button is
/// shown, without it the bowl button is hidden; on the other screens the skip button follows
/// `skippable` and the bowl button is hidden (`show()` and `show(true)` both unhide the skip
/// button); `isScreenUp = true`, Proceed hidden, and the skip button's `screenDisabled`. The
/// confirm button, `touchCard`, the banner and the top panel's hitboxes are display and input.
pub fn reopen(g: &mut Game) {
    g.ui.screen = CurrentScreen::CardReward;
    let has_bowl = abstract_player::has_relic(g, RelicId::SingingBowl);
    let s = &mut g.ui.card_reward;
    if !s.draft && !s.codex && !s.discovery_mode && !s.choose_one {
        s.skip_hidden = !s.skippable;
        s.bowl_hidden = !has_bowl;
    } else {
        s.skip_hidden = !s.skippable;
        s.bowl_hidden = true;
    }
    g.ui.is_screen_up = true;
    proceed_button::hide(g);
    g.ui.card_reward.skip_screen_disabled = true;
}

/// `onClose()` (:693-702): the Twitch vote and the controller cursor, neither game logic.
pub fn on_close(_g: &mut Game) {}

/// The inputs of a CARD_CHOICE or CARD_REWARD decision (protocol.md §7.2), as the oracle
/// enumerates them (`Decisions.cardReward`): a pick of every reward card, `skip` while the skip
/// button is shown, and out of combat `opt 0` while the Singing Bowl button is shown.
pub fn legal(g: &Game, mut push: impl FnMut(RewardClick)) {
    let s = &g.ui.card_reward;
    for i in 0..s.reward_group.len() {
        push(RewardClick::Pick(i));
    }
    if !s.skip_hidden {
        push(RewardClick::Skip);
    }
    if g.room.phase != RoomPhase::Combat && !s.bowl_hidden {
        push(RewardClick::Bowl);
    }
}
