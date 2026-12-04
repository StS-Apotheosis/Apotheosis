//! Java: com/megacrit/cardcrawl/screens/CombatRewardScreen.java — the reward screen (DESIGN §6
//! item 5): `open()` (the end-battle block, chests, Calling Bell, events), `open(String)` (the
//! labelled form of Tiny House, Orrery and Cauldron: Proceed hidden, the overlay cancel button
//! shown), `openCombat(label, smoked)` (after a mug or a Smoke Bomb), `setupItemReward` (the room's
//! rewards plus the card reward(s)), `reopen`, the per-pass `update()` (`rewardViewUpdate`: a
//! clicked item's `claimReward`), `positionRewards` (`hasTakenAll`), `clear`.
//!
//! **Inputs.** `opt i` is a click on reward item `i` (the oracle sets its hitbox's `clicked`;
//! `input::apply_input` stores it in [`CombatRewardScreen::click`] and `update` consumes it in the
//! next pass's screen stage); `confirm` is the Proceed button and `skip` the overlay cancel button
//! (both consumed in the overlay stage, `ui::proceed_button`, `ui::cancel_button`); with neither
//! button shown, `confirm` is the top panel's map button and `skip` its deck button's round trip
//! (consumed in the top-panel stage, `ui::top_panel`; [`legal`]).
//! `room.update()` does not run under COMBAT_REWARD (J:dungeons/AbstractDungeon.java:2204-2206).
//!
//! **Display, not ported:** the tip, the banner, the labels (`setLabel`), `rewardAnimTimer`,
//! `tipY`, the controller input, the effects, `UnlockTracker.markRelicAsSeen` (profile).

use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::enums::CurrentScreen;
use crate::generated::ids::RelicId;
use crate::rewards::reward_item::{self, RewardItem, RewardType};
use crate::rooms::RoomClass;
use crate::ui::{cancel_button, proceed_button};

/// A click on the screen (the oracle's grammar, java/oracle/src/sts/oracle/Decisions.java
/// `combatReward`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewardScreenClick {
    /// `opt i`: reward item `i`'s hitbox.
    Item(usize),
    /// `confirm`: the Proceed button (through Calling Bell's skip tip).
    Proceed,
    /// `skip`: the overlay cancel button (labelled screens).
    Cancel,
    /// `confirm` when neither Proceed nor the cancel button is shown: the top panel's map button
    /// (`TopPanel.updateMapButtonLogic`, J:ui/panels/TopPanel.java:839-842; see [`legal`]).
    MapButton,
    /// `skip` when neither Proceed nor the cancel button is shown: the top panel's deck button and
    /// its deck view's "Return" (`TopPanel.updateDeckViewButtonLogic`, J:ui/panels/TopPanel.java:
    /// 735-739; `CancelButton.update`), back on this screen with its cancel button (see
    /// [`legal`]).
    DeckButton,
}

/// `AbstractDungeon.combatRewardScreen`: the fields game logic reads (:31-44).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CombatRewardScreen {
    /// `rewards` (:31): the screen's list, a copy of the room's plus the card reward(s) at
    /// `setupItemReward`; claims, `takeReward` and the Singing Bowl remove from it.
    pub rewards: Vec<RewardItem>,
    /// `hasTakenAll` (:33).
    pub has_taken_all: bool,
    /// `labelOverride != null` (:34): the labelled form (`open(String)`, `openCombat`); the text
    /// is display.
    pub label_override: bool,
    /// `mug`, `smoke` (:35-36).
    pub mug: bool,
    pub smoke: bool,
    /// Not Java: the reward item clicked at the current decision (see the module docs).
    pub click: Option<usize>,
}

/// `update()` (:45-52): `rewardViewUpdate()` (the debug tip and the effects are display).
pub fn update(g: &mut Game) {
    reward_view_update(g);
}

/// `rewardViewUpdate()` (:111-149): for each item in order, `r.update()` (the clicked item's
/// `isDone = true`, J:rewards/RewardItem.java:224-241), then a done item's `claimReward()`: on
/// success it leaves the list, else `isDone` is reset (a potion with no free slot flashes the top
/// panel red and shows the potion tip: display). Then `positionRewards()` and `setLabel()` if
/// something left. The fade, `tipY` and the controller input are display.
///
/// The screen's items copy the room's (Java shares the objects): a claimed item keeps `isDone`
/// true, so the room's object is marked too ([`RewardItem::room_slot`]). A later `open` in the
/// same room would copy it with `isDone` set and the next update claim it again, as the jar's
/// aliasing does; unreachable in Acts 1-3 (one SHOP-tier relic per shop, which the Courier never
/// restocks, and every event or campfire opener clears `rewards` first): the synthetic test
/// `a_claimed_item_stays_done_in_the_room_and_a_reopen_claims_it_again` pins the jar's aliasing.
fn reward_view_update(g: &mut Game) {
    if let Some(k) = g.ui.combat_reward.click.take()
        && k < g.ui.combat_reward.rewards.len()
    {
        // RewardItem.update(): `if (hb.clicked) { hb.clicked = false; isDone = true; }`
        g.ui.combat_reward.rewards[k].is_done = true;
    }
    let mut removed_something = false;
    let mut i = 0;
    while i < g.ui.combat_reward.rewards.len() {
        if g.ui.combat_reward.rewards[i].is_done {
            let slot = g.ui.combat_reward.rewards[i].room_slot;
            if reward_item::claim_reward(g, i) {
                if let Some(it) = slot.and_then(|s| g.room.rewards.get_mut(s as usize)) {
                    it.is_done = true;
                }
                g.ui.combat_reward.rewards.remove(i);
                removed_something = true;
                // Iterator.remove(): the next element now sits at `i`.
                continue;
            } else {
                // POTION: topPanel.flashRed(), the potion tip (display); every kind: isDone = false
                g.ui.combat_reward.rewards[i].is_done = false;
            }
        }
        i += 1;
    }
    if removed_something {
        position_rewards(g);
        // setLabel(): the Proceed button's text
    }
}

/// `setupItemReward()` (:66-99): `rewards = new ArrayList<>(room.rewards)`; unless the room's
/// event forbids cards (`noCardsInRewards`: the Lab, the Gremlin Wheel) or the room is a
/// TreasureRoom or RestRoom, a card reward (added only if it has cards), and a second one in a
/// plain monster room with Prayer Wheel (not an elite or boss room; the Vintage mod's branch is
/// off); then Proceed is shown, `hasTakenAll = false`, `positionRewards()`. `rewardAnimTimer` and
/// `justClickedLeft` are display and input.
fn setup_item_reward(g: &mut Game) {
    // Not Java: the screen shows the room's items, so their pre-drawn parts are public from here
    // (`RewardItem::hidden`, the determinizer's).
    if g.room.rewards.iter().any(|it| it.hidden.is_some()) {
        crate::world::mark(g, crate::world::WorldRead::HiddenReward); // not Java: crate::world
    }
    for it in &mut g.room.rewards {
        it.hidden = None;
    }
    g.ui.combat_reward.rewards = g.room.rewards.clone();
    for (k, it) in g.ui.combat_reward.rewards.iter_mut().enumerate() {
        it.room_slot = Some(k as u32);
    }
    // `(room.event == null || !room.event.noCardsInRewards) && !(TreasureRoom) && !(RestRoom)`
    // (:70-72): a chest's, a Dig's, a Lab's and the Wheel's screens have no card reward, and no
    // card is drawn on cardRng for one (`new RewardItem()` is inside the condition).
    let event_forbids = g.room.event.as_ref().is_some_and(|e| e.no_cards_in_rewards);
    if !event_forbids && !matches!(g.room.class, RoomClass::TreasureRoom | RoomClass::RestRoom) {
        // `!ModHelper.isModEnabled("Vintage") || !(room instanceof MonsterRoom)`: true
        if let Some(card_reward) = RewardItem::card(g)
            && !card_reward.cards.is_empty()
        {
            g.ui.combat_reward.rewards.push(card_reward);
        }
        if g.room.class.is_monster_room()
            && abstract_player::has_relic(g, RelicId::PrayerWheel)
            && g.room.class != RoomClass::MonsterRoomElite
            && g.room.class != RoomClass::MonsterRoomBoss
            && let Some(card_reward) = RewardItem::card(g)
            && !card_reward.cards.is_empty()
        {
            g.ui.combat_reward.rewards.push(card_reward);
        }
    }
    proceed_button::show(g);
    g.ui.combat_reward.has_taken_all = false;
    position_rewards(g);
}

/// `positionRewards()` (:101-109): the items' positions (display); `hasTakenAll` once the list
/// is empty.
pub fn position_rewards(g: &mut Game) {
    if g.ui.combat_reward.rewards.is_empty() {
        g.ui.combat_reward.has_taken_all = true;
    }
}

/// `reopen()` (:246-266): `room.rewardTime = true`, `screen = COMBAT_REWARD`, `isScreenUp =
/// true`; a labelled screen (not after a mug or a Smoke Bomb) shows the cancel button, every
/// other the Proceed button. The fade, the top panel's hover, the banner and the label are
/// display.
pub fn reopen(g: &mut Game) {
    g.room.reward_time = true;
    g.ui.screen = CurrentScreen::CombatReward;
    g.ui.is_screen_up = true;
    let s = &g.ui.combat_reward;
    if s.label_override && !s.mug && !s.smoke {
        cancel_button::show(g);
    } else {
        proceed_button::show(g);
    }
    // setLabel()
}

/// `open(String setLabel)` (:268-290), the labelled form (Tiny House, Orrery, Cauldron):
/// `rewardTime = true`, the label, `mug = smoke = false`, the screen up, `setupItemReward()`,
/// then Proceed hidden and the cancel button shown (SKIP is that button, DESIGN §4.10 V33).
pub fn open_labelled(g: &mut Game) {
    g.room.reward_time = true;
    g.ui.combat_reward.label_override = true;
    g.ui.combat_reward.mug = false;
    g.ui.combat_reward.smoke = false;
    // tip, tipY, rewardAnimTimer, unhoverHitboxes: display
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::CombatReward;
    // dynamicBanner.appear(setLabel), showBlackScreen: display
    setup_item_reward(g);
    proceed_button::hide(g);
    cancel_button::show(g);
    // markRelicAsSeen: profile
}

/// `openCombat(setLabel, smoked)` (:296-322) after a mug (`smoked` false: `mug = true`) or a
/// Smoke Bomb (`smoke = true`): `rewardTime = true`, the label, the screen up; without the smoke
/// `setupItemReward()`, with it only `proceedButton.show()` (the screen's list is left as it was:
/// the room's own rewards are never shown after an escape).
pub fn open_combat(g: &mut Game, smoked: bool) {
    g.room.reward_time = true;
    g.ui.combat_reward.label_override = true;
    g.ui.combat_reward.mug = !smoked;
    g.ui.combat_reward.smoke = smoked;
    // tip, tipY, rewardAnimTimer, unhoverHitboxes: display
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::CombatReward;
    // dynamicBanner.appear(setLabel), showBlackScreen: display
    if !g.ui.combat_reward.smoke {
        setup_item_reward(g);
        // markRelicAsSeen: profile
    } else {
        proceed_button::show(g);
    }
    // setLabel()
}

/// `open()` (:324-346), the plain form (the end-battle block, chests, Calling Bell, events):
/// `rewardTime = true`, `mug = smoke = false`, the screen up, no label, Proceed hidden, then
/// `setupItemReward()` (which shows Proceed again).
pub fn open(g: &mut Game) {
    g.room.reward_time = true;
    // tip: display
    g.ui.combat_reward.mug = false;
    g.ui.combat_reward.smoke = false;
    // tipY, rewardAnimTimer, unhoverHitboxes: display
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::CombatReward;
    // dynamicBanner.appear(getRandomBannerLabel()): display (an unseeded MathUtils draw)
    g.ui.combat_reward.label_override = false;
    proceed_button::hide(g);
    // showBlackScreen: display
    setup_item_reward(g);
    // setLabel(); markRelicAsSeen: display and profile
}

/// `clear()` (:362-364): `rewards.clear()`.
pub fn clear(g: &mut Game) {
    g.ui.combat_reward.rewards.clear();
}

/// `hasEmptyPotionSlot()`: a `PotionSlot` among the player's potions (the oracle's test for a
/// potion item's legality, java/oracle/src/sts/oracle/Decisions.java).
fn has_empty_potion_slot(g: &Game) -> bool {
    g.player.potions.iter().any(Option::is_none)
}

/// The inputs of a COMBAT_REWARD decision (protocol.md §7.3), as the oracle enumerates them
/// (`Decisions.combatReward`): `opt i` for every item whose `claimReward` can succeed (a potion
/// item needs Sozu or a free slot, J:rewards/RewardItem.java:263-280: the agent may discard a
/// potion first), `confirm` while the Proceed button is shown, `skip` while the cancel button is.
///
/// **The dead end:** a labelled screen (Cauldron's, Orrery's) shows the cancel button and no
/// Proceed (`reopen`, :252-263); a plain one-card grid opened over it (a Bottled relic or Dolly's
/// Mirror bought in the same shop) closes back to it and then hides the cancel button whenever
/// the screen it returned to is not SHOP (J:screens/select/GridCardSelectScreen.java:232-238,
/// 256-262). The real game then shows no button at all (the Courier campaign's failures fd44cc2f
/// and 49f650d1: both engines reached no decision); the top panel's buttons stay enabled at
/// COMBAT_REWARD. Two are offered:
/// - `confirm` = the map button ([`RewardScreenClick::MapButton`], J:ui/panels/TopPanel.java:
///   807-825, 839-842), the direct way on: it opens the map as Proceed would and leaves the shop;
/// - `skip` = the deck button's round trip ([`RewardScreenClick::DeckButton`], :714-739): the
///   deck view opens over the screen and its "Return" closes it, `openPreviousScreen` reopens
///   the labelled screen (J:dungeons/AbstractDungeon.java:2566-2574, 2615-2617) with its cancel
///   button shown again (`reopen`, :245-254), and that screen's `skip` then returns to the shop
///   room, whose merchant stays clickable (the Fable review of b113, D2-1; the user's decision).
///
/// The settings button's round trip (:576-580) lands on the same state and is not offered.
pub fn legal(g: &Game, mut push: impl FnMut(RewardScreenClick)) {
    for (i, it) in g.ui.combat_reward.rewards.iter().enumerate() {
        if it.ty == RewardType::Potion
            && !abstract_player::has_relic(g, RelicId::Sozu)
            && !has_empty_potion_slot(g)
        {
            continue;
        }
        push(RewardScreenClick::Item(i));
    }
    if !g.ui.proceed.hidden {
        push(RewardScreenClick::Proceed);
    } else if g.ui.cancel_button.hidden {
        push(RewardScreenClick::MapButton);
        push(RewardScreenClick::DeckButton);
    }
    if !g.ui.cancel_button.hidden {
        push(RewardScreenClick::Cancel);
    }
}
