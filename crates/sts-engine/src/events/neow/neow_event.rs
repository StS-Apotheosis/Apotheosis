//! Java: com/megacrit/cardcrawl/neow/NeowEvent.java — the run's first dialog. Under the pinned
//! profile and a typed seed (`Settings.seedSet`, `!isStandardRun()`, `_SPIRITS` 1, NEOW_INTRO
//! seen; notes/design.md "Scope details"): `bossCount = 1`, screen 1 with one "continue" button,
//! then `blessing()` (`rng = new Random(Settings.seed)`, four `NeowReward`s, screen 3), an
//! option's `activate()` and the "proceed" button (screen 99 → `openMap()`). `miniBlessing`
//! (`bossCount == 0`) is ported but unreachable; `dailyBlessing` (screen 10) and `endlessBlight`
//! (999) are out of scope (daily and Endless modes) and stop the episode.

use crate::events::neow::neow_reward::{self, NeowReward};
use crate::events::{self, EventClass, EventData, EventType, OptionRow, ev, ev_mut};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::EventId;
use crate::rng::StsRandom;

/// `NeowEvent`.
pub struct NeowEvent;

/// The generated id the class registers under (`EventId::Neow`).
pub const ID: EventId = EventId::Neow;

crate::java_fields! {
    /// The instance fields (:43-50) in javap order; `npc` (an `AnimatedNpc`, render) is in the
    /// oracle gate's `UNDECLARED_ALLOWED`; `rewards` is the `neow_rewards` list type (its
    /// `activated` and `cursed` decide the polls). `rng` and `waitingToSave` are statics
    /// (`RngBundle::neow`; the save is stubbed).
    pub struct Fields {
        /// `screenNum` (:45): the class's own, shadowing `AbstractEvent.screenNum`.
        screen_num: i32 = "screenNum",
        boss_count: i32 = "bossCount",
        set_phase_to_event: bool = "setPhaseToEvent",
        rewards: Vec<NeowReward> = "rewards",
        pick_card: bool = "pickCard",
    }
}

/// `OPTIONS` indices of the "Neow Event" strings the dialog uses (`characters.json`): 0 the
/// Endless-mode button, 1 "Continue" (screens 0, 1), 3 "Proceed to the map" (screen 99).
const OPT_CONTINUE: i32 = 1;
const OPT_PROCEED: i32 = 3;

impl EventClass for NeowEvent {
    /// Every option's effect is ported, with the daily and Endless screens stopping the episode.
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Room;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Neow(Fields {
            screen_num: 2,
            boss_count: 0,
            set_phase_to_event: false,
            rewards: Vec::with_capacity(4),
            pick_card: false,
        })
    }

    /// `NeowEvent(boolean isDone)` (:55-112) with `isDone = false`: `waitingToSave = false`, the
    /// npc and the voice line (`MathUtils`, cosmetic), `roomEventText.clear()`; `bossCount`
    /// (:69-80): not Endless, `!isStandardRun()` under a typed seed → `seedSet` → 1; `body = ""`;
    /// `shouldSkipNeowDialog()` false; NEOW_INTRO seen → `screenNum = 1`, `talk(TEXT[random(1,
    /// 3)])` (an `InfiniteSpeechBubble`: a logic-free effect the settle whitelist ignores) and one
    /// button `OPTIONS[1]`; the `LevelTransitionTextOverlayEffect` is cosmetic; `hasDialog`,
    /// `hasFocus`.
    fn construct(g: &mut Game) {
        ev_mut(g).dialog.clear();
        let f = Self::f_mut(g);
        f.boss_count = 1;
        f.screen_num = 1;
        let e = ev_mut(g);
        e.dialog.add_option(OPT_CONTINUE, &[], false);
        e.has_dialog = true;
        e.has_focus = true;
    }

    /// `update()` (:123-164) after `super.update()`: the `pickCard` poll (daily mods only:
    /// `pickCard` is never set), every reward's `update()`, `setPhaseToEvent` (the room's phase
    /// EVENT once), a second `buttonEffect` check (a no-op after `super.update()` consumed the
    /// press), and the POST_NEOW save once the relics are done (stubbed).
    fn update(g: &mut Game) {
        if Self::f(g).pick_card && !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() {
            crate::content_missing(g, "NeowEvent.pickCard (daily mods)");
            return;
        }
        let n = Self::f(g).rewards.len();
        for k in 0..n {
            neow_reward::update(g, k);
        }
        if !Self::f(g).set_phase_to_event {
            g.room.phase = RoomPhase::Event;
            Self::f_mut(g).set_phase_to_event = true;
        }
        if !ev(g).dialog.wait_for_input {
            let b = ev_mut(g).dialog.get_selected_option();
            Self::button_effect(g, b);
        }
        // waitingToSave && !isScreenUp && topLevelEffects.isEmpty() && relicsDoneAnimating →
        // saveIfAppropriate(POST_NEOW): the save is stubbed (O7).
    }

    /// `buttonEffect(buttonPressed)` (:171-239) on the class's `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                // dismissBubble, talk(TEXT[4]): cosmetic
                if Self::f(g).boss_count == 0 {
                    mini_blessing(g);
                } else {
                    blessing(g);
                }
            }
            1 => {
                // dismissBubble, logger
                if Self::f(g).boss_count == 0 {
                    mini_blessing(g);
                } else {
                    blessing(g);
                }
            }
            2 => {
                if button_pressed == 0 {
                    blessing(g);
                } else {
                    events::open_map(g);
                }
            }
            3 => {
                // dismissBubble: cosmetic
                ev_mut(g).dialog.clear_remaining_options();
                if (0..=3).contains(&button_pressed) {
                    neow_reward::activate(g, button_pressed as usize);
                    // talk(TEXT[8] / TEXT[9]): cosmetic
                }
                Self::f_mut(g).screen_num = 99;
                let e = ev_mut(g);
                e.dialog.update_option(0, OPT_PROCEED, &[], false);
                e.dialog.clear_remaining_options();
                // waitingToSave = true: the save is stubbed
            }
            10 => crate::content_missing(g, "NeowEvent.dailyBlessing (daily mods)"),
            999 => crate::content_missing(g, "NeowEvent.endlessBlight (Endless mode)"),
            _ => events::open_map(g),
        }
    }

    /// The NEOW options table: on screen 3 each reward's (type, drawback, slot, the label's two
    /// numbers); on the other screens the single button with no reward (`label` -1).
    fn options(g: &Game, out: &mut Vec<OptionRow>) {
        let f = Self::f(g);
        let dialog = &ev(g).dialog;
        if f.screen_num == 3 {
            for (i, r) in f.rewards.iter().enumerate() {
                let enabled = dialog.options.get(i).is_some_and(|o| !o.disabled);
                let mut row = r.option_row(i);
                row.enabled = enabled;
                out.push(row);
            }
        } else {
            for (i, o) in dialog.options.iter().enumerate() {
                out.push(OptionRow {
                    label: -1,
                    p: [-1, i as i32, 0, 0],
                    names: None,
                    enabled: !o.disabled,
                });
            }
        }
    }
}

/// `miniBlessing()` (:365-375): `AbstractDungeon.bossCount = 0` (track A's field; read only by
/// the death screen), the bubble and talk (cosmetic), two rewards, the buttons, screen 3.
fn mini_blessing(g: &mut Game) {
    let r0 = NeowReward::new_mini(g, true);
    let r1 = NeowReward::new_mini(g, false);
    let f = NeowEvent::f_mut(g);
    f.rewards.push(r0);
    f.rewards.push(r1);
    let e = ev_mut(g);
    e.dialog.clear_remaining_options();
    e.dialog.update_option(0, 0, &[], false);
    e.dialog.add_option(0, &[], false);
    NeowEvent::f_mut(g).screen_num = 3;
}

/// `blessing()` (:377-394): `rng = new Random(Settings.seed)`, `AbstractDungeon.bossCount = 0`,
/// the bubble and talk (cosmetic), the four rewards (categories 0-3, in order), the four buttons,
/// screen 3.
fn blessing(g: &mut Game) {
    crate::world::mark(g, crate::world::WorldRead::Seed); // not Java: crate::world (the seed read)
    g.rng.neow = Some(StsRandom::new(crate::rng::fix::neow_base(g.seed)));
    for category in 0..4 {
        let r = NeowReward::new(g, category);
        NeowEvent::f_mut(g).rewards.push(r);
    }
    let e = ev_mut(g);
    e.dialog.clear_remaining_options();
    e.dialog.update_option(0, 0, &[], false);
    e.dialog.add_option(0, &[], false);
    e.dialog.add_option(0, &[], false);
    e.dialog.add_option(0, &[], false);
    NeowEvent::f_mut(g).screen_num = 3;
}
