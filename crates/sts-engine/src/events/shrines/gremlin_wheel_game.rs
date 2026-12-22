//! Java: com/megacrit/cardcrawl/events/shrines/GremlinWheelGame.java (`Wheel of Change`) — spin
//! for one of six results rolled on `miscRng` at the click: 100 gold (200/300 in later acts), a
//! random screenless relic through the COMBAT_REWARD screen, a full heal, a Decay, a card
//! removal, or 10% (15% at A15+) of the max HP as HP loss.
//!
//! **Time.** The dialog's first button hides the dialog and arms the spin; after the wheel bounces
//! in, the spin button is the EVENT decision (`Decisions.specialEvent`: `startSpin && bounceTimer
//! == 0 && !buttonPressed`, `opt 0`). The click starts seven seconds of animation whose only logic
//! is `preApplyResult()` at the end (the gold is paid there) and the dialog's return: the pass
//! that consumes the click runs it all ([`update`]). The timers (`bounceTimer`, `animTimer`) and
//! the angles are the oracle gate's `UNDECLARED_ALLOWED` (their values at a decision depend on
//! the frame count); the flags are what Java leaves at each decision.

use crate::cards::card_group;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::{DamageType, RoomPhase};
use crate::generated::ids::{CardId, EventId};
use crate::rooms::abstract_room;
use crate::screens::{combat_reward_screen, grid_select_screen};
use crate::settle::DecisionKind;
use crate::{rng, site};

/// `GremlinWheelGame` (`Wheel of Change`).
pub struct GremlinWheelGame;

/// The generated id the class registers under (`EventId::WheelOfChange`).
pub const ID: EventId = EventId::WheelOfChange;

crate::java_enum! {
    /// `GremlinWheelGame.CUR_SCREEN` (:472-477).
    pub enum CurScreen { Intro = "INTRO", Leave = "LEAVE", Spin = "SPIN", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance fields (:41-68) in javap order. `resultAngle`, `tmpAngle`, `bounceTimer`,
    /// `animTimer`, `buttonHb`, the textures, `imgX`, `imgY`, `wheelAngle` and `color` are the
    /// animation: the oracle gate's `UNDECLARED_ALLOWED`.
    pub struct Fields {
        screen: CurScreen = "screen",
        result: i32 = "result",
        start_spin: bool = "startSpin",
        finish_spin: bool = "finishSpin",
        done_spinning: bool = "doneSpinning",
        bounce_in: bool = "bounceIn",
        spin_velocity: f32 = "spinVelocity",
        gold_amount: i32 = "goldAmount",
        purge_result: bool = "purgeResult",
        button_pressed: bool = "buttonPressed",
        hp_loss_percent: f32 = "hpLossPercent",
    }
}

impl EventClass for GremlinWheelGame {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    const HIDDEN_PREROLL: bool = true;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::WheelOfChange(Fields {
            screen: CurScreen::Intro,
            result: 0,
            start_spin: false,
            finish_spin: false,
            done_spinning: false,
            bounce_in: true,
            spin_velocity: 200.0,
            gold_amount: 0,
            purge_result: false,
            button_pressed: false,
            hp_loss_percent: 0.1,
        })
    }

    /// `GremlinWheelGame()` (:71-86): the images (display), `noCardsInRewards = true`, the loss
    /// percentage at A15+, one button (OPTIONS 0), `setGold()` (:88-96: 100 in Exordium, 200 in
    /// TheCity, 300 in TheBeyond), `hasDialog`, `hasFocus`.
    fn construct(g: &mut Game) {
        ev_mut(g).no_cards_in_rewards = true;
        if g.ascension_level >= 15 {
            Self::f_mut(g).hp_loss_percent = 0.15;
        }
        intro_page(g);
        Self::f_mut(g).gold_amount = match g.act_num {
            1 => 100,
            2 => 200,
            3 => 300,
            _ => 0,
        };
        let e = ev_mut(g);
        e.has_dialog = true;
        e.has_focus = true;
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO before
    /// its button: no spin armed, `startSpin` and `buttonPressed` false), through the constructor's
    /// own builder ([`intro_page`]). The result's page from the field `result`; the spin (its
    /// dialog hidden) and the page after the result are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        let f = Self::f(g);
        match f.screen {
            CurScreen::Intro if !f.start_spin && !f.button_pressed => intro_page(g),
            CurScreen::Complete if (0..=5).contains(&f.result) => {
                result_button(g);
                if Self::f(g).result == 5 {
                    return Ok(Relabelled::LiveValue);
                }
            }
            _ => return Err("unexpected spin phase"),
        }
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::relabel_hidden`]): the spin. Hiding an image
    /// dialog keeps its first button until the spin resolves.
    fn relabel_hidden(g: &mut Game) -> Result<bool, &'static str> {
        let f = Self::f(g);
        let spin = f.screen == CurScreen::Intro && f.start_spin && !f.button_pressed;
        if spin {
            ev_mut(g).dialog.add_option(0, &[], false);
        }
        Ok(spin)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the LEAVE page and what the result
    /// opened (the relic's reward
    /// screen, the purge grid).
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        let f = Self::f(g);
        let picker = if f.purge_result {
            Picker::Purge
        } else if f.result == 1 {
            Picker::Reward
        } else {
            Picker::Closed
        };
        Ok((f.screen == CurScreen::Leave).then_some((8, picker)))
    }

    /// `update()` (:99-159) after `super.update()`: `updatePosition()` (display), `purgeLogic()`
    /// (:282-292), the spin button's click (:103-116), then the spin, its finish and the result
    /// (:118-154) in one pass (module docs), and a second `buttonEffect` check (a no-op).
    fn update(g: &mut Game) {
        // purgeLogic
        if Self::f(g).purge_result && !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() {
            let c = crate::events::deck_selected_uid(g, 0);
            card_group::master_deck_remove_card(g, c);
            // PurgeCardEffect: display
            g.ui.grid.deck_selected.clear();
            ev_mut(g).has_focus = false;
            Self::f_mut(g).purge_result = false;
        }
        let click = ev_mut(g).click.take();
        if click.is_some() && Self::f(g).start_spin && !Self::f(g).button_pressed {
            // :108-111: buttonPressed, the WHEEL sound
            Self::f_mut(g).button_pressed = true;
        }
        if Self::f(g).start_spin && Self::f(g).button_pressed {
            // :118-128 the spin runs out: finishSpin, startSpin = false, tmpAngle;
            // :129-139 the finish runs out: finishSpin = false, doneSpinning;
            // :140-153 doneSpinning: the bounce out, then `preApplyResult()`, the dialog shown,
            // COMPLETE.
            let f = Self::f_mut(g);
            f.start_spin = false;
            f.finish_spin = false;
            f.done_spinning = false;
            f.bounce_in = false;
            ev_mut(g).dialog.clear_all_dialogs();
            pre_apply_result(g);
            ev_mut(g).dialog.show();
            Self::f_mut(g).screen = CurScreen::Complete;
        }
    }

    /// `buttonEffect(buttonPressed)` (:210-236).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                if button_pressed == 0 {
                    ev_mut(g).dialog.hide();
                    let result = rng!(
                        g,
                        MiscRng.random_range(0, 5),
                        site!("GremlinWheelGame#buttonEffect")
                    );
                    // resultAngle (MathUtils.random: cosmetic), wheelAngle, bounceTimer 2.0,
                    // animTimer 2.0
                    let f = Self::f_mut(g);
                    f.result = result;
                    f.start_spin = true;
                    f.spin_velocity = 1500.0;
                }
            }
            CurScreen::Complete => {
                apply_result(g);
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(8, &[], false);
                Self::f_mut(g).screen = CurScreen::Leave;
            }
            CurScreen::Leave => events::open_map(g),
            // "UNHANDLED CASE"
            CurScreen::Spin => {}
        }
    }

    /// The determinizer's re-roll (`crate::determinize`): at the spin button (the one decision
    /// between the roll at the first button, :215, and its reveal by `preApplyResult`), `result`
    /// is rolled again as the first button rolls it, on the determinized `miscRng`. Before the
    /// first button nothing is rolled; after the spin the result's button shows it.
    fn determinize(g: &mut Game) {
        let f = Self::f(g);
        if f.start_spin && !f.button_pressed {
            let result = rng!(
                g,
                MiscRng.random_range(0, 5),
                site!("GremlinWheelGame#buttonEffect")
            );
            Self::f_mut(g).result = result;
        }
    }

    /// The spin button (`Decisions.specialEvent`): `startSpin && bounceTimer == 0 &&
    /// !buttonPressed` → `opt 0`.
    fn special_legal(g: &Game, push: &mut dyn FnMut(usize)) -> Option<DecisionKind> {
        let f = Self::f(g);
        if f.start_spin && !f.button_pressed {
            push(0);
            Some(DecisionKind::Event)
        } else {
            None
        }
    }
}

/// The constructor's button (:81): OPTIONS 0. [`GremlinWheelGame::construct`]'s and
/// [`GremlinWheelGame::relabel`]'s.
fn intro_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(0, &[], false);
}

/// `preApplyResult()` (:178-207): the result's text and button (OPTIONS 1-6; the HP loss's number
/// is `(int)(maxHealth * hpLossPercent)`, javap i2f, fmul, f2i); the gold is paid here.
fn pre_apply_result(g: &mut Game) {
    result_button(g);
    if GremlinWheelGame::f(g).result == 0 {
        let gold = GremlinWheelGame::f(g).gold_amount;
        abstract_player::gain_gold(g, gold);
    }
}

// The game already paid the gold before it reported this page.
fn result_button(g: &mut Game) {
    match GremlinWheelGame::f(g).result {
        0 => ev_mut(g).dialog.add_option(1, &[], false),
        1 => ev_mut(g).dialog.add_option(2, &[], false),
        2 => ev_mut(g).dialog.add_option(3, &[], false),
        3 => ev_mut(g).dialog.add_option(4, &[], false),
        4 => ev_mut(g).dialog.add_option(5, &[], false),
        _ => {
            let loss = (g.player.c.max_hp as f32 * GremlinWheelGame::f(g).hp_loss_percent) as i32;
            ev_mut(g).dialog.add_option(6, &[loss], false);
        }
    }
}

/// `applyResult()` (:238-280).
fn apply_result(g: &mut Game) {
    match GremlinWheelGame::f(g).result {
        0 => ev_mut(g).has_focus = false,
        1 => {
            g.room.rewards.clear();
            let tier = abstract_dungeon::return_random_relic_tier(g);
            let r = abstract_dungeon::return_random_screenless_relic(g, tier);
            abstract_room::add_relic_object_to_rewards(g, r);
            g.room.phase = RoomPhase::Complete;
            combat_reward_screen::open(g);
            ev_mut(g).has_focus = false;
        }
        2 => {
            let max = g.player.c.max_hp;
            abstract_player::heal(g, max);
            ev_mut(g).has_focus = false;
        }
        3 => {
            let curse = events::new_card(g, CardId::Decay);
            events::obtain_in_effect_list(g, curse);
            ev_mut(g).has_focus = false;
        }
        4 => {
            let cards = events::purgeable_without_bottled(g);
            if !cards.is_empty() {
                grid_select_screen::open_master_deck(g, cards, 1, false, false, false, true);
                // roomEventText.hide(): the room dialog, empty here
                GremlinWheelGame::f_mut(g).purge_result = true;
            }
        }
        _ => {
            // sounds: cosmetic
            let amt = (g.player.c.max_hp as f32 * GremlinWheelGame::f(g).hp_loss_percent) as i32;
            let mut info = DamageInfo::new(None, amt, DamageType::HpLoss);
            abstract_player::damage(g, &mut info);
        }
    }
}
