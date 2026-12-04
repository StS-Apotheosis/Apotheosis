//! Java: com/megacrit/cardcrawl/screens/select/BossRelicSelectScreen.java — the boss chest's
//! relic choice (DESIGN §6 item 11): `open` on the chest's three relics, the per-pass `update()`
//! (a relic's click: `AbstractRelic.update` → `bossObtainLogic` → `obtain()`, R-RELIC; then
//! `relicObtainLogic`; the screen's cancel button: `relicSkipLogic`), `reopen`. The blight
//! branches are an Act-4 custom mod; the shine effects, banner, smoke, controller, touch confirm
//! and Twitch votes are display.
//!
//! **Inputs.** `opt i` takes relic i (the oracle hovers it and sets `hb.clicked`), `skip` clicks
//! the screen's `MenuCancelButton`; `input::apply_input` stores the click in
//! [`BossRelicSelectScreen::click`] and [`update`] consumes it in the next pass's screen stage.

use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CurrentScreen;
use crate::generated::ids::RelicId;
use crate::relics::{self, Relic};
use crate::rewards::chests;
use crate::rooms::RoomClass;
use crate::ui::{cancel_button, proceed_button};

/// A click on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossRelicClick {
    /// Relic `i`'s hitbox (`relics.get(i).hb.clicked`).
    Pick(usize),
    /// The screen's own `cancelButton.hb.clicked`.
    Skip,
}

/// `AbstractDungeon.bossRelicScreen`: the logic fields (:44-47).
#[derive(Clone, Debug, PartialEq)]
pub struct BossRelicSelectScreen {
    /// `isDone` (:44).
    pub is_done: bool,
    /// `relics` (:45): the chest's relics while the screen is up (cleared when `isDone`).
    pub relics: Vec<Relic>,
    /// `cancelButton.isHidden` (a `MenuCancelButton`, :47; hidden until `show`): `skip` is legal
    /// exactly when it is false.
    pub cancel_hidden: bool,
    /// Not Java: the click injected at the current decision (see the module docs).
    pub click: Option<BossRelicClick>,
}

impl Default for BossRelicSelectScreen {
    fn default() -> Self {
        BossRelicSelectScreen {
            is_done: false,
            relics: Vec::new(),
            cancel_hidden: true,
            click: None,
        }
    }
}

/// `open(chosenRelics)` (:372-407): `refresh()`, the lists cleared, the cancel button shown, the
/// screen up, Proceed hidden, the three relics spawned into the slots (positions: display;
/// `spawn` sets `isObtained = false`, J:relics/AbstractRelic.java:149-168) and marked seen.
pub fn open(g: &mut Game, chosen_relics: Vec<Relic>) {
    // confirmButton.hideInstantly(), touchRelic/touchBlight = null: touch screen
    refresh(g);
    let s = &mut g.ui.boss_relic;
    s.relics.clear();
    // blights.clear(): Act 4
    s.cancel_hidden = false; // cancelButton.show(TEXT[3])
    // dynamicBanner.appear, smokeImg: display
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::BossReward;
    proceed_button::hide(g);
    // overlayMenu.showBlackScreen(): display
    for mut r in chosen_relics {
        // r.spawn(x, y); r.hb.move(...): display, and `isObtained = false`, `isAnimating = true`.
        r.is_obtained = false;
        g.ui.boss_relic.relics.push(r);
    }
    // UnlockTracker.markRelicAsSeen: profile; mayVote/updateVote: Twitch
}

/// `refresh()` (:409-413): `isDone = false`, a new (hidden) cancel button, the shine timer.
fn refresh(g: &mut Game) {
    let s = &mut g.ui.boss_relic;
    s.is_done = false;
    s.cancel_hidden = true;
    s.click = None;
}

/// `reopen()` (:330-339): `refresh()`, the cancel button shown, `screen = BOSS_REWARD`, Proceed
/// hidden (`isScreenUp` is set by `closeCurrentScreen`'s tail). The confirm button, banner and
/// black screen are display.
pub fn reopen(g: &mut Game) {
    refresh(g);
    g.ui.boss_relic.cancel_hidden = false;
    g.ui.screen = CurrentScreen::BossReward;
    proceed_button::hide(g);
}

/// `update()` (:71-105): each relic's `update()` (its click: `bossObtainLogic`, :360-392 of
/// AbstractRelic.java) and `relicObtainLogic` for an obtained one; the close when `isDone`;
/// then `updateCancelButton()` (`relicSkipLogic`).
pub fn update(g: &mut Game) {
    // updateConfirmButton (touch), shine effects, updateControllerInput: display
    let click = g.ui.boss_relic.click.take();
    let n = g.ui.boss_relic.relics.len();
    for i in 0..n {
        // AbstractRelic.update (J:relics/AbstractRelic.java:306-393): `hb.clicked && !isObtained`
        // → `bossObtainLogic()`; the fly-in and glow are display (R-RELIC completes the obtained
        // relic's fly-in at the next pass's overlay stage).
        if click == Some(BossRelicClick::Pick(i)) && !g.ui.boss_relic.relics[i].is_obtained {
            boss_obtain_logic(g, i);
        }
        if g.ui.boss_relic.relics[i].is_obtained {
            relic_obtain_logic(g, i);
        }
    }
    if g.ui.boss_relic.is_done {
        g.ui.boss_relic.is_done = false;
        // mayVote = false; updateVote(): Twitch
        cancel_button::hide(g);
        g.ui.boss_relic.relics.clear();
        abstract_dungeon::close_current_screen(g);
    }
    // updateCancelButton() (:260-266)
    if click == Some(BossRelicClick::Skip) && !g.ui.boss_relic.cancel_hidden {
        relic_skip_logic(g);
    }
}

/// `AbstractRelic.bossObtainLogic()` (J:relics/AbstractRelic.java:409-419): `obtain()` unless
/// the relic is one of the four starter swaps (Holy Water, Black Blood, Ring of the Serpent,
/// Frozen Core); then `isObtained = true` (the flare position is display).
fn boss_obtain_logic(g: &mut Game, i: usize) {
    let id = g.ui.boss_relic.relics[i].id;
    if !is_starter_swap(id) {
        // `obtain()` then `isObtained = true` on the held relic (`relics::boss_obtain_logic`).
        let r = g.ui.boss_relic.relics[i].clone();
        relics::boss_obtain_logic(g, r);
    }
    g.ui.boss_relic.relics[i].is_obtained = true;
}

/// `relicId.equals("Black Blood") || "Ring of the Serpent" || "FrozenCore" || "HolyWater"`
/// (J:screens/select/BossRelicSelectScreen.java:205): the relics that replace the starter relic
/// (`instantObtain(player, 0, true)`), one per class's boss pool (the Ironclad's, the Silent's,
/// the Defect's, the Watcher's). The test is the same for every class, as in Java.
pub fn is_starter_swap(id: RelicId) -> bool {
    matches!(
        id,
        RelicId::BlackBlood | RelicId::RingOfTheSerpent | RelicId::FrozenCore | RelicId::HolyWater
    )
}

/// `relicObtainLogic(r)` (:207-228): metrics, `choseRelic = true`, `isDone = true`,
/// `rewardPopOutTimer = 99999` (readiness: Proceed is shown by the relic's fly-in completion,
/// J:relics/AbstractRelic.java:349-357), Proceed hidden; a starter swap is `instantObtain(player,
/// 0, true)` and resets the timer to 0.25.
fn relic_obtain_logic(g: &mut Game, i: usize) {
    // metricData.boss_relics: metrics
    g.room.chose_relic = true;
    g.ui.boss_relic.is_done = true;
    // rewardPopOutTimer = 99999.0F: readiness only (DESIGN §4.8)
    proceed_button::hide(g);
    let id = g.ui.boss_relic.relics[i].id;
    if is_starter_swap(id) {
        let r = g.ui.boss_relic.relics[i].clone();
        relics::instant_obtain_at(g, r, 0, true);
        // rewardPopOutTimer = 0.25F: readiness only
    }
}

/// `relicSkipLogic()` (:246-258): in the boss treasure room the chest closes again
/// (`BossChest.close`: `isOpen = false`, so the chest can be reopened), `closeCurrentScreen()`,
/// `rewardPopOutTimer = 0.25F` (readiness), Proceed hidden.
fn relic_skip_logic(g: &mut Game) {
    if g.room.class == RoomClass::TreasureRoomBoss && g.ui.screen == CurrentScreen::BossReward {
        chests::close(g);
    }
    abstract_dungeon::close_current_screen(g);
    proceed_button::hide(g);
    // mayVote = false; updateVote(): Twitch
}

/// The inputs of a BOSS_RELIC decision, as the oracle enumerates them (`Decisions.bossReward`):
/// none while any relic is already obtained; else `opt i` per relic and `skip` while the screen's
/// cancel button is shown.
pub fn legal(g: &Game, mut push: impl FnMut(BossRelicClick)) {
    let s = &g.ui.boss_relic;
    if s.relics.iter().any(|r| r.is_obtained) {
        return;
    }
    for i in 0..s.relics.len() {
        push(BossRelicClick::Pick(i));
    }
    if !s.cancel_hidden {
        push(BossRelicClick::Skip);
    }
}
