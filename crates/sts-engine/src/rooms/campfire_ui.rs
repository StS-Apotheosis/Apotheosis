//! Java: com/megacrit/cardcrawl/rooms/CampfireUI.java — the rest site's option list
//! (`initializeButtons`), the per-pass `update()` that consumes a click on an option and runs the
//! `hideStuffTimer`, and `reopen()`. Bubbles, fire, the character's slide, scrolling, the touch
//! confirm button and controller input are display.
//!
//! **Inputs.** The oracle clicks the i-th *usable* button (`opt i`, `Decisions.campfire`);
//! `input::apply_input` stores that button's index in [`CampfireUi::click`] and [`update`]
//! consumes it in the next pass's room stage, as `AbstractCampfireOption.update()` would
//! (J:ui/campfire/AbstractCampfireOption.java:35-71).

use crate::actions::TICK;
use crate::cards::card_group;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::relics;
use crate::ui::campfire::{self, CampfireOption};

/// `CampfireUI`'s logic fields (:34-38). `hidden` is a Java static reset by the constructor and
/// `reopen()`; every rest room builds a new `CampfireUI`, so a field is equivalent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampfireUi {
    /// `hidden` (:34, static).
    pub hidden: bool,
    /// `somethingSelected` (:35).
    pub something_selected: bool,
    /// `hideStuffTimer` (:36): 0.5 s, decremented by `TICK` once per room stage while
    /// `somethingSelected` (DESIGN §4.7); stored as the float's bits (exact Java float
    /// arithmetic, `Eq`).
    pub hide_stuff_timer: u32,
    /// `buttons` (:38), in list order.
    pub buttons: Vec<CampfireOption>,
    /// Not Java: the index into `buttons` of the option the agent clicked at the current
    /// decision (see the module docs).
    pub click: Option<usize>,
}

/// `hideStuffTimer = 0.5F` (:36, and `reopen()`).
const HIDE_STUFF_TIME: f32 = 0.5;

impl CampfireUi {
    /// `new CampfireUI()` (:63-72): `hidden = false`, `initializeButtons()`; the bubble count and
    /// message are display (the message draws `MathUtils.random`, unseeded).
    pub fn new(g: &mut Game) -> CampfireUi {
        let mut ui = CampfireUi {
            hidden: false,
            something_selected: false,
            hide_stuff_timer: HIDE_STUFF_TIME.to_bits(),
            buttons: Vec::new(),
            click: None,
        };
        ui.initialize_buttons(g);
        ui
    }

    /// `initializeButtons()` (:78-112): Rest, Smith (usable with an upgradable card; the Midas
    /// mod is off), the relics' options, the relics' usability vetoes, then Recall with the final
    /// act available and the ruby key not held (after the vetoes, so no relic disables it); with
    /// no usable option the room is COMPLETE at once (`waitTimer = 0` is the combat gate's
    /// static).
    fn initialize_buttons(&mut self, g: &mut Game) {
        self.buttons.push(CampfireOption::rest(true));
        let upgradable = !card_group::master_deck_upgradable(g).is_empty();
        self.buttons.push(CampfireOption::smith(upgradable));
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::add_campfire_option(g, i, &mut self.buttons);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
        for co in &mut self.buttons {
            for i in 0..g.player.relics.len() {
                if !relics::can_use_campfire_option(g, i, co) {
                    co.usable = false;
                    break;
                }
            }
        }
        // :95-97 `Settings.isFinalActAvailable && !Settings.hasRubyKey`.
        if g.final_act.available && !g.final_act.ruby {
            self.buttons.push(CampfireOption::recall());
        }
        let cannot_proceed = self.buttons.iter().all(|o| !o.usable);
        if cannot_proceed {
            g.room.combat_start_pending = false; // AbstractRoom.waitTimer = 0.0F
            g.room.phase = RoomPhase::Complete;
        }
    }

    /// `reopen()` (:323-327): `hidden = false`, `hideStuffTimer = 0.5F`, `somethingSelected =
    /// false` (the overlay cancel button on a Smith or Toke grid, J:ui/buttons/CancelButton.java:
    /// 97-104).
    pub fn reopen(&mut self) {
        self.hidden = false;
        self.hide_stuff_timer = HIDE_STUFF_TIME.to_bits();
        self.something_selected = false;
    }

    /// The usable buttons, in list order: the oracle's `opt i` numbering.
    pub fn usable(&self) -> impl Iterator<Item = (usize, &CampfireOption)> + '_ {
        self.buttons.iter().enumerate().filter(|(_, o)| o.usable)
    }
}

/// `CampfireUI.update()` (:108-128): the buttons' `update()` while not hidden (the clicked one
/// runs its option, `AbstractCampfireOption.update()` :35-71: `hb.clicked` fires it, then
/// `somethingSelected = true`), then the hide timer.
pub fn update(g: &mut Game) {
    let Some(ui) = g.room.campfire.as_mut() else {
        return;
    };
    // updateCharacterPosition, updateTouchscreen, updateControllerInput, the scroll bar, the bob
    // effect: display
    let click = ui.click.take();
    if !ui.hidden {
        // updateBubbles, updateFire: display
        let hidden_now = ui.hidden;
        let mut i = 0;
        while i < g.room.campfire.as_ref().expect("campfire").buttons.len() {
            if click == Some(i) && !hidden_now {
                let o = g.room.campfire.as_ref().expect("campfire").buttons[i];
                // `this.hb.clicked = false`; `!Settings.isTouchScreen`: useOption(), then the
                // campfire's somethingSelected.
                campfire::use_option(g, o);
                g.room
                    .campfire
                    .as_mut()
                    .expect("campfire")
                    .something_selected = true;
            }
            i += 1;
        }
    }
    let ui = g.room.campfire.as_mut().expect("campfire");
    if ui.something_selected {
        let t = f32::from_bits(ui.hide_stuff_timer) - TICK;
        ui.hide_stuff_timer = t.to_bits();
        if t < 0.0 {
            ui.hidden = true;
        }
    }
}
