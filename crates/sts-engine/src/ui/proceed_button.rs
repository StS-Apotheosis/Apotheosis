//! Java: com/megacrit/cardcrawl/ui/buttons/ProceedButton.java — the Proceed button
//! (`overlayMenu.proceedButton`): `show`/`hide` (its `isHidden`, which the oracle's MAP-`confirm`
//! and COMBAT_REWARD-`confirm` legality read) and its click (`update`, :82-200, in the overlay
//! stage): to the boss treasure room after a boss's rewards, to the map after any other room's
//! rewards or a done room, out of the act from the boss treasure room (`goToNextDungeon`: the act
//! transition, or `Outcome::ActEnd`), and from the Act-3 boss room to A20's second boss or the
//! VictoryRoom (`goToDoubleBoss`, `goToVictoryRoomOrTheDoor`: the run's end, M5). The slide,
//! hover, label and font are display; of the first-time tips only Calling Bell's "skip these
//! relics?" tip has state (`callingBellCheck`, [`calling_bell_tip`]).

use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::{CurrentScreen, RoomPhase};
use crate::generated::ids::EventId;
use crate::rewards::reward_item::RewardType;
use crate::rooms::RoomClass;
use crate::screens::dungeon_map_screen;

/// The button's logic state: `isHidden` (:52), `callingBellCheck` (:55) and the pending click.
/// Every dungeon constructor builds a new `OverlayMenu`, so a new button (J:dungeons/
/// AbstractDungeon.java:253, 297; J:core/OverlayMenu.java:38).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProceedButton {
    /// `isHidden` (:52): a new button is hidden.
    pub hidden: bool,
    /// `callingBellCheck` (:55), true in a new button (:65): the first Proceed of the act on a
    /// reward screen with exactly three relic items opens Calling Bell's tip and clears it.
    /// Not dumped (format 1).
    pub calling_bell_check: bool,
    /// Not Java: `hb.clicked`, injected at the current decision (the oracle's `confirm`) and
    /// consumed by [`update`] in the next pass's overlay stage.
    pub clicked: bool,
}

impl Default for ProceedButton {
    fn default() -> Self {
        ProceedButton {
            hidden: true,
            calling_bell_check: true,
            clicked: false,
        }
    }
}

/// `show()` (:329-334): `isHidden = false` when hidden.
pub fn show(g: &mut Game) {
    g.ui.proceed.hidden = false;
}

/// `hide()` (:322-327): `isHidden = true` when shown.
pub fn hide(g: &mut Game) {
    g.ui.proceed.hidden = true;
}

/// `hideInstantly()` (:316-320).
pub fn hide_instantly(g: &mut Game) {
    g.ui.proceed.hidden = true;
}

/// `update()` (:82-200): the click, while shown.
pub fn update(g: &mut Game) {
    if g.ui.proceed.hidden {
        g.ui.proceed.clicked = false;
        return;
    }
    // wavyTimer, hb.update, hover, the reward items' flash: display
    if !std::mem::take(&mut g.ui.proceed.clicked) {
        return;
    }
    let room = g.room.class;
    // :101-112 `AbstractDungeon.id.equals("TheBeyond")`: Act 3's boss room (the act's boss gave
    // no rewards, so the screen is NONE and the branches below do nothing more); `"TheEnding"`:
    // Act 4's, the Heart's (no rewards either). Exordium's and TheCity's boss rooms fall through
    // to their reward screen's Proceed.
    if room == RoomClass::MonsterRoomBoss && g.act_num == 3 {
        if g.ascension_level >= 20 && g.boss_list.len() == 2 {
            go_to_double_boss(g);
        } else {
            // `!Settings.isEndless`
            go_to_victory_room_or_the_door(g);
        }
    } else if room == RoomClass::MonsterRoomBoss && g.act_num == 4 {
        go_to_true_victory_room(g);
    }
    if g.ui.screen == CurrentScreen::CombatReward && room != RoomClass::TreasureRoomBoss {
        if room == RoomClass::MonsterRoomBoss {
            go_to_treasure_room(g);
        } else if room == RoomClass::EventRoom {
            // :117-131 a non-combat event's reward screen closes back to the event's dialog
            // (Proceed hidden); the seven `instanceof` classes open the map: Mushrooms, Masked
            // Bandits, Dead Adventurer, Lab, Colosseum, Mysterious Sphere and Mind Bloom (the
            // Java's order, :119-125).
            let to_map = matches!(
                g.room.event.as_deref().map(|e| e.id),
                Some(
                    EventId::Mushrooms
                        | EventId::MaskedBandits
                        | EventId::DeadAdventurer
                        | EventId::Lab
                        | EventId::Colosseum
                        | EventId::MysteriousSphere
                        | EventId::MindBloom
                )
            );
            abstract_dungeon::close_current_screen(g);
            if to_map {
                dungeon_map_screen::open(g, false);
                g.ui.previous_screen = Some(CurrentScreen::CombatReward);
            } else {
                hide(g);
            }
        } else {
            // :133-143 the CARD_REWARD_TIP first-time tip: seen in the pinned profile
            // (`prefs/STSTips/CARD_REWARD_TIP = true`).
            // :145-159 Calling Bell's skip tip (three relic items, `callingBellCheck`).
            if calling_bell_tip(g) {
                return;
            }
            if room == RoomClass::NeowRoom {
                g.room.phase = RoomPhase::Complete;
            }
            // :156-162 recordCardSkipMetrics: metrics
            abstract_dungeon::close_current_screen(g);
            dungeon_map_screen::open(g, false);
            g.ui.previous_screen = Some(CurrentScreen::CombatReward);
        }
    } else if room == RoomClass::TreasureRoomBoss {
        // Settings.isDemo is false.
        go_to_next_dungeon(g);
    } else if room != RoomClass::MonsterRoomBoss {
        dungeon_map_screen::open(g, false);
        hide(g);
    }
    // the slide: display
}

/// `goToTreasureRoom()` (:208-216): the node `(-1, 15)` with a `TreasureRoomBoss`, the screen
/// closed, the transition started, the button hidden.
fn go_to_treasure_room(g: &mut Game) {
    // music.fadeOutTempBGM(): audio
    g.next_room = Some(crate::map::BOSS_NODE);
    g.next_room_class = Some(RoomClass::TreasureRoomBoss);
    abstract_dungeon::close_current_screen(g);
    abstract_dungeon::next_room_transition_start(g);
    hide(g);
}

/// `goToTrueVictoryRoom()` (:208-216): the node `(3, 4)` with a `new TrueVictoryRoom()` (whose
/// constructor hides this button at once, J:rooms/TrueVictoryRoom.java:14), the screen closed,
/// the transition started, the button hidden; the music is audio. Its room's entry ends the run
/// (`rooms::true_victory_room`, `Outcome::Victory`).
fn go_to_true_victory_room(g: &mut Game) {
    g.next_room = Some(crate::dungeons::the_ending::TRUE_VICTORY_NODE);
    g.next_room_class = Some(RoomClass::TrueVictoryRoom);
    hide_instantly(g);
    abstract_dungeon::close_current_screen(g);
    abstract_dungeon::next_room_transition_start(g);
    hide(g);
}

/// `goToVictoryRoomOrTheDoor()` (:218-227): the node `(-1, 15)` with a `new
/// VictoryRoom(EventType.HEART)`, the screen closed, the transition started, the button hidden;
/// the music is audio. Its room's entry ends the run (`rooms::victory_room`, `Outcome::Victory`).
fn go_to_victory_room_or_the_door(g: &mut Game) {
    g.next_room = Some(crate::map::BOSS_NODE);
    g.next_room_class = Some(RoomClass::VictoryRoom);
    abstract_dungeon::close_current_screen(g);
    abstract_dungeon::next_room_transition_start(g);
    hide(g);
}

/// `goToDoubleBoss()` (:229-239): A20's second Act-3 boss, `bossKey = bossList.get(0)` (the
/// first boss's room removed its own head on entry, J:rooms/MonsterRoomBoss.java:19-22), then a
/// new `MonsterRoomBoss` at `(-1, 15)` entered as `goToTreasureRoom` enters the chest; the music is
/// audio. Leaving the first boss room pops `monsterList` as every boss room's exit does
/// (J:dungeons/AbstractDungeon.java:1806-1812).
fn go_to_double_boss(g: &mut Game) {
    // `bossKey = bossList.get(0)`: a plain write, not `setBoss`.
    crate::world::mark(g, crate::world::WorldRead::BossList); // not Java: crate::world (the hidden head read)
    g.boss_key = Some(g.boss_list[0]);
    g.next_room = Some(crate::map::BOSS_NODE);
    g.next_room_class = Some(RoomClass::MonsterRoomBoss);
    abstract_dungeon::close_current_screen(g);
    abstract_dungeon::next_room_transition_start(g);
    hide(g);
}

/// `goToNextDungeon(room)` (:250-276): `noPick()` metrics when no relic was chosen, Calling
/// Bell's tip ([`calling_bell_tip`]), the fade-out and `isDungeonBeaten = true`: the act's end
/// (the next pass's fading stage completes the fade, `abstract_dungeon::update_fading`: the next
/// act is built at that pass's end under `Stop::Never`, else the episode ends `ACT_END`).
fn go_to_next_dungeon(g: &mut Game) {
    // !choseRelic → bossRelicScreen.noPick(): metrics
    // :255-269 relicCount == 3 && callingBellCheck: the tip
    if calling_bell_tip(g) {
        return;
    }
    // music: audio
    abstract_dungeon::fade_out(g);
    g.is_dungeon_beaten = true;
    hide(g);
}

/// Calling Bell's "skip these relics?" tip (:145-159 in `update`, :255-269 in `goToNextDungeon`;
/// DESIGN V33): with exactly three RELIC items on `combatRewardScreen` and `callingBellCheck`
/// set, the click clears `callingBellCheck` and, the list being non-empty, opens an `FtueTip`
/// (`TipType.CARD_REWARD`) instead of proceeding. The pinned tip profile does not gate it.
///
/// The oracle's `confirm` here is one composite input (`Decisions.proceedPastCallingBellTip`):
/// Proceed, the tip's "Got it" once the tip is up, Proceed again once the reward screen is back
/// with Proceed shown. The engine runs that sequence inside this click: the tip's `openScreen`
/// (J:ui/FtueTip.java:53-71), its dismissal (`FtueTip.update`, :73-84: a CARD_REWARD tip calls
/// `closeCurrentScreen()`), then the second click. The passes Java runs between them change
/// nothing: under FTUE `ftue.update()` then `room.update()` with a screen up (the boss treasure
/// room's COMPLETE branch and its open chest do nothing, J:rooms/AbstractRoom.java:382-403,
/// J:rewards/chests/AbstractChest.java:103-112), then `combatRewardScreen.update()` with no
/// item clicked. What the tip leaves is screen state: `openScreen` sets `previousScreen =
/// COMBAT_REWARD`, and the dismissal's `closeCurrentScreen` reopens COMBAT_REWARD and, with
/// `rewardTime` set (Calling Bell's `combatRewardScreen.open()`), sets `previousScreen =
/// COMBAT_REWARD` again (J:dungeons/AbstractDungeon.java:2561-2573). `goToNextDungeon` closes
/// no screen, so the act ends with it; the other rooms' path closes the reward screen, which
/// drops it (:2455-2457) before the map opens. Returns whether the second click ran.
fn calling_bell_tip(g: &mut Game) -> bool {
    let relic_count =
        g.ui.combat_reward
            .rewards
            .iter()
            .filter(|i| i.ty == RewardType::Relic)
            .count();
    if relic_count != 3 || !g.ui.proceed.calling_bell_check {
        return false;
    }
    g.ui.proceed.calling_bell_check = false;
    if g.ui.combat_reward.rewards.is_empty() {
        return false;
    }
    // ftue = new FtueTip(LABEL[0], MSG[0], x, y, TipType.CARD_REWARD) → openScreen (:53-71):
    // header, body, position and the "Got it" button are display.
    abstract_player::release_card(g);
    if g.ui.is_screen_up {
        // dynamicBanner.hide(): display
        g.ui.previous_screen = Some(g.ui.screen);
    }
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::Ftue;
    // overlayMenu.showBlackScreen(): display
    // The tip's "Got it" (FtueTip.update, :73-84): not a POWER tip, so closeCurrentScreen().
    abstract_dungeon::close_current_screen(g);
    // Proceed again (callingBellCheck is now false).
    g.ui.proceed.clicked = true;
    update(g);
    true
}
