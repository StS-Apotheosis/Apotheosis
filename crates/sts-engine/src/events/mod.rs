//! Java: com/megacrit/cardcrawl/events/AbstractEvent.java,
//! com/megacrit/cardcrawl/events/AbstractImageEvent.java,
//! com/megacrit/cardcrawl/events/RoomEventDialog.java,
//! com/megacrit/cardcrawl/events/GenericEventDialog.java,
//! com/megacrit/cardcrawl/ui/buttons/LargeDialogOptionButton.java,
//! com/megacrit/cardcrawl/helpers/EventHelper.java (`getEvent(key)`, :230-342) and
//! com/megacrit/cardcrawl/dungeons/AbstractDungeon.java (`generateEvent`, `getShrine`,
//! `getEvent`, :1998-2127) — the event object the current room holds ([`EventState`]: the `AbstractEvent` fields, its dialog and its class's fields), the
//! class trait ([`EventClass`]: one method per overridable method with the base body as the
//! default) and the list ([`event_classes!`]).
//!
//! **Adding a class** is its file (`impl EventClass for …`), its `pub mod` line in its directory
//! and its line in [`event_classes!`]'s list below; the list derives everything else (the
//! [`EventData`] variant, [`is_implemented`], every dispatcher's arm, the declared fields and their
//! dump).
//!
//! **Time (R-GATE, DESIGN §4.8).** An event's `waitTimer` (0.1 s under FAST_MODE) is the gate
//! before its dialog first shows: [`WaitTimer::Pending`] until the event's first `update()`, when
//! the dialog shows and the buttons accept clicks. The dialogs' `animateTimer`s only fade; the
//! oracle waits them out (DESIGN §4.11 "oracle-only readiness"). An event's own timers (Match and
//! Keep's `waitTimer`, the Wheel's spin) are the classes' gates ([`EventClass::gate_pending`]).
//!
//! **Inputs.** `opt i` presses the i-th dialog button (`LargeDialogOptionButton.pressed`; the
//! oracle's `Decisions.event`), which the dialog's `update()` consumes in the next pass's room
//! stage (`AbstractRoom.update`, EVENT phase: `event.updateDialog()`), and the event's `update()`
//! then calls `buttonEffect(getSelectedOption())`. The two special events (the Wheel's spin
//! button, Match and Keep's cards) take `opt i` as [`EventState::click`], consumed by their own
//! `update()` ([`EventClass::special_legal`]).

pub mod beyond;
mod card_dialog;
pub use card_dialog::Picker;
pub mod city;
pub mod exordium;
pub mod neow;
pub mod shrines;

use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{ClassInfo, JavaFields, NoFields};
use crate::canonical::json::Value;
use crate::cards::{CardRef, card_group};
use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::{CardRarity, RoomPhase};
use crate::generated::ids::{CardId, EncounterId, EventId, PotionId, RelicId};
use crate::helpers::card_library;
use crate::monsters::monster_group;

use crate::rng::{Stream, StsRandom};
use crate::rooms::RoomClass;
use crate::screens::dungeon_map_screen;
use crate::settle::DecisionKind;
use crate::vfx::card_manip::show_card_and_obtain_effect;
use crate::{draw, site};

/// `AbstractEvent.type` as the constructors set it: `AbstractEvent()` → ROOM (the dialog is
/// `roomEventText`, a `RoomEventDialog`), `AbstractImageEvent(..)` → IMAGE (`imageEventText`, a
/// `GenericEventDialog`). TEXT has no event in the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventType {
    Room,
    Image,
}

/// `AbstractEvent.waitTimer` as a gate (module docs): `Pending` while `> 0`, `Zero` once the
/// first `update()` showed the dialog (`waitTimer = 0.0F`), `Negative` for a room event with no
/// dialog, whose timer runs below zero and never returns (J:events/AbstractEvent.java:88-93).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitTimer {
    Pending,
    Zero,
    Negative,
}

/// The label of the "[ Proceed ]" button the base `showProceedScreen` writes (J:events/
/// AbstractEvent.java:141-146: the literal `"[ #bProceed ]"`; J:events/AbstractImageEvent.java:
/// 50-55: the "Proceed Screen" strings' `DESCRIPTIONS[0]`): no event's own OPTIONS index, so the
/// last slot of the option-label vocabulary (DESIGN §7.4: 24 allocated, max 18 used).
pub const PROCEED_LABEL: i32 = 23;

/// One `LargeDialogOptionButton` of a dialog: `isDisabled` and `pressed` (J:ui/buttons/
/// LargeDialogOptionButton.java:36-37), plus what the RL env shows of its text (DESIGN §6 item
/// 6, §7.4): the index into the event's OPTIONS array of the string the label starts with, and
/// the numbers the text carries (a price, a heal, an HP cost), public by construction since the
/// real button shows them. The preview card or relic is display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogOption {
    pub label: i32,
    pub params: [i32; 3],
    pub nparams: u8,
    pub disabled: bool,
    pub pressed: bool,
}

impl DialogOption {
    pub fn new(label: i32, params: &[i32], disabled: bool) -> DialogOption {
        let mut p = [0; 3];
        for (i, &v) in params.iter().enumerate().take(3) {
            p[i] = v;
        }
        DialogOption {
            label,
            params: p,
            nparams: params.len().min(3) as u8,
            disabled,
            pressed: false,
        }
    }

    pub fn params(&self) -> &[i32] {
        &self.params[..self.nparams as usize]
    }
}

/// Not Java (the state reader): what [`EventClass::relabel`] says of the page it rebuilt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relabelled {
    /// Every label and number is the page's own: built from the class's fields and from values
    /// no input of the page moves.
    Exact,
    /// A number the page computed inline from a value its potion verbs can move (HP, max HP),
    /// rebuilt from that value now: the page's own unless such a potion was drunk on the page.
    /// The reader names it in `Loaded::approximate` ([`LIVE_LABELS`]). Usually only a label's
    /// number; for Face Trader the rebuilt static (`damage`) is also the touch's HP loss, so the
    /// page's logic can then differ from Java's too.
    LiveValue,
}

/// The name `Loaded::approximate` gives a page rebuilt from a live value ([`Relabelled::LiveValue`]).
pub const LIVE_LABELS: &str = "event.labels";

/// The event's dialog: `RoomEventDialog` (its statics `optionList`, `selectedOption`,
/// `waitForInput` and its `show`, J:events/RoomEventDialog.java:25, 40-42) or
/// `GenericEventDialog` (`optionList`, the statics `selectedOption`, `waitForInput`, `show`,
/// J:events/GenericEventDialog.java:30, 51-53). One event uses one of them; the other stays empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventDialog {
    pub kind: EventType,
    /// `optionList`, in order (the button's `slot` is its index).
    pub options: Vec<DialogOption>,
    /// `selectedOption` (-1).
    pub selected_option: i32,
    /// `waitForInput` (true).
    pub wait_for_input: bool,
    /// `show`: the dialog is on screen and its buttons poll (false).
    pub show: bool,
}

impl EventDialog {
    pub fn new(kind: EventType) -> EventDialog {
        EventDialog {
            kind,
            options: Vec::with_capacity(4),
            selected_option: -1,
            wait_for_input: true,
            show: false,
        }
    }

    /// `update()` (RoomEventDialog :44-74, GenericEventDialog :73-94): while shown, the first
    /// pressed button becomes `selectedOption` and `waitForInput` drops (the colour, word and
    /// animation updates are display; GenericEventDialog also waits for `animateTimer == 0`, a
    /// fade).
    pub fn update(&mut self) {
        if self.show {
            for i in 0..self.options.len() {
                if self.options[i].pressed && self.wait_for_input {
                    self.selected_option = i as i32;
                    self.options[i].pressed = false;
                    self.wait_for_input = false;
                }
            }
        }
    }

    /// `getSelectedOption()` (RoomEventDialog :76-79, GenericEventDialog :107-110).
    pub fn get_selected_option(&mut self) -> i32 {
        self.wait_for_input = true;
        self.selected_option
    }

    /// `clear()` (RoomEventDialog :81-85; GenericEventDialog :128-138, which also hides).
    pub fn clear(&mut self) {
        self.options.clear();
        self.wait_for_input = true;
        if self.kind == EventType::Image {
            self.show = false;
        }
    }

    /// `show()`/`show(text)` (RoomEventDialog :87-102) and `show(title, text)` (GenericEventDialog
    /// :147-157): the dialog is on screen (its fade is display).
    pub fn show(&mut self) {
        self.show = true;
    }

    /// `hide()`: RoomEventDialog's (:104-120) also clears the buttons; GenericEventDialog's
    /// static (:120-122) only hides.
    pub fn hide(&mut self) {
        self.show = false;
        if self.kind == EventType::Room {
            self.options.clear();
        }
    }

    /// `addDialogOption(text[, isDisabled][, preview])` (RoomEventDialog :126-156) and
    /// `setDialogOption(text[, isDisabled][, preview])` (GenericEventDialog :183-245): a new
    /// button at the end.
    pub fn add_option(&mut self, label: i32, params: &[i32], disabled: bool) {
        self.options
            .push(DialogOption::new(label, params, disabled));
    }

    /// `updateDialogOption(slot, text[, isDisabled][, preview])` (RoomEventDialog :158-160:
    /// `optionList.set(slot, …)`; GenericEventDialog :247-305: set when `slot` is in range, else
    /// add): a new button (unpressed) in the slot.
    pub fn update_option(&mut self, slot: usize, label: i32, params: &[i32], disabled: bool) {
        let b = DialogOption::new(label, params, disabled);
        if slot < self.options.len() {
            self.options[slot] = b;
        } else {
            self.options.push(b);
        }
    }

    /// `removeDialogOption(slot)` (RoomEventDialog :122-124; GenericEventDialog :163-171, which
    /// checks the range).
    pub fn remove_option(&mut self, slot: usize) {
        if slot < self.options.len() {
            self.options.remove(slot);
        }
    }

    /// `clearRemainingOptions()` (RoomEventDialog :175-179, GenericEventDialog :173-181): every
    /// button but the first.
    pub fn clear_remaining_options(&mut self) {
        self.options.truncate(1);
    }

    /// `clearAllDialogs()` (GenericEventDialog :159-161).
    pub fn clear_all_dialogs(&mut self) {
        self.options.clear();
    }
}

/// The current room's event: the `AbstractEvent` fields game logic reads (J:events/
/// AbstractEvent.java:25-50), its dialog and its class's fields.
#[derive(Clone, Debug, PartialEq)]
pub struct EventState {
    pub id: EventId,
    pub kind: EventType,
    /// `waitTimer` (:40, 0.1F under FAST_MODE) as a gate.
    pub wait_timer: WaitTimer,
    /// `hasFocus` (:38).
    pub has_focus: bool,
    /// `hasDialog` (:42).
    pub has_dialog: bool,
    /// `screenNum` (:43), the base field: the classes that redeclare `private int screenNum`
    /// shadow it with their own (`java_fields!`); `showProceedScreen` writes this one.
    pub screen_num: i32,
    /// `combatTime` (:48).
    pub combat_time: bool,
    /// `noCardsInRewards` (:49).
    pub no_cards_in_rewards: bool,
    pub dialog: EventDialog,
    /// Not Java: the pending `opt i` of a special event (the Wheel's spin button, a Match and
    /// Keep card), consumed by the class's `update()`.
    pub click: Option<usize>,
    /// The class's fields.
    pub data: EventData,
}

impl EventState {
    /// A new event object before its class's constructor body: `AbstractEvent()` (:52-57) and,
    /// for an image event, `AbstractImageEvent(title, body, imgUrl)` (J:events/
    /// AbstractImageEvent.java:17-25: both dialogs cleared, `noCardsInRewards = false`; the
    /// title, body and image are display).
    pub fn base(id: EventId, kind: EventType, data: EventData) -> EventState {
        EventState {
            id,
            kind,
            wait_timer: WaitTimer::Pending,
            has_focus: false,
            has_dialog: false,
            screen_num: 0,
            combat_time: false,
            no_cards_in_rewards: false,
            dialog: EventDialog::new(kind),
            click: None,
            data,
        }
    }

    /// `waitTimer == 0.0F` (J:rooms/EventRoom.java:31).
    pub fn wait_timer_zero(&self) -> bool {
        self.wait_timer == WaitTimer::Zero
    }

    /// The Java class name under `com.megacrit.cardcrawl` (protocol.md §8).
    pub fn java_class(&self) -> &'static str {
        self.id.java_class()
    }
}

/// One row of the options table the RL env shows for a NEOW or EVENT decision (DESIGN §7.4):
/// `label` is the event's option label index (EVENT) or the Neow reward type (NEOW; -1 on
/// Neow's intro and proceed screens), `p` the whitelisted parameters (EVENT: the button's
/// numbers, `DialogOption::params`, then 0; NEOW: the drawback, the button slot, then the label's
/// two numbers, `NeowReward::params`), `names` the entity the row's text names (EVENT; see
/// [`Named`]), `enabled` whether `opt i` is legal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OptionRow {
    pub label: i32,
    pub p: [i32; 4],
    pub names: Option<Named>,
    pub enabled: bool,
}

/// The card, potion, relic or encounter an event's button names in its text, or that the page's
/// text names for the button that leads to it (RL env only, DESIGN §7.4's whitelist): We Meet
/// Again's potion and card (J:events/shrines/WeMeetAgain.java:34-36, :48-50), Dead Adventurer's
/// elite (J:events/exordium/DeadAdventurer.java:60-74). Set by the class's
/// [`EventClass::options`]; `None` for every other button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    /// A card and its upgrades (the button's name, with its `+`, and the card preview).
    Card {
        id: CardId,
        upgrades: i32,
    },
    Potion(PotionId),
    Relic(RelicId),
    Encounter(EncounterId),
}

/// Implemented by [`event_classes!`] for the classes of its list, so a class file without its
/// line there does not compile.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not in the list of `event_classes!`",
    label = "add `EventId::… => module::{Self}` to the list in events/mod.rs",
    note = "registering a class is its `pub mod` line and its line in the family's list"
)]
pub trait Registered {}

/// One event class: `AbstractEvent`'s overridable methods that have a ported call site, plus the
/// constructor. Each default is the base body; a class overrides what its Java class overrides.
/// The class's fields are read with `Self::f(g)` and written with `Self::f_mut(g)`; the base
/// fields and the dialog through [`ev`]/[`ev_mut`].
pub trait EventClass: Registered {
    /// Content registration: whether the class and everything it creates (cards, relics,
    /// encounters) is ported. The event lists refuse content whose class is not.
    const PORTED: bool;
    /// `AbstractEvent.type` after the constructor: which dialog the class uses.
    const TYPE: EventType;
    /// The class's private instance fields ([`java_fields!`](crate::java_fields)), or
    /// [`NoFields`].
    type Fields: JavaFields;
    /// Not Java: whether the class pre-rolls private state that the determinizer resamples
    /// ([`EventClass::determinize`]: the hook runs only for a class that sets this, so a hook
    /// cannot exist without it). While the room holds such an event every pass of the engine is
    /// marked as a read of the world (`crate::world`, `WorldRead::Event`): a search over
    /// determinized copies then never takes one world's line through this event for all of them.
    const HIDDEN_PREROLL: bool = false;

    /// The field initialisers (`EventData::X(Fields { … })`).
    fn new_data() -> EventData;

    /// The constructor body after `super(…)` and the initialisers: the dialog's buttons and
    /// whatever the class rolls or reads (`g.room.event` is this event already).
    fn construct(g: &mut Game);

    /// `onEnterRoom()` (J:events/AbstractEvent.java:67-68): sounds in every in-scope class.
    fn on_enter_room(_g: &mut Game) {}

    /// `buttonEffect(buttonPressed)` (:80), abstract.
    fn button_effect(g: &mut Game, button_pressed: i32);

    /// The class's `update()` after `super.update()` (the UPDATE-LOGIC polls: a grid selection,
    /// Neow's rewards).
    fn update(_g: &mut Game) {}

    /// `reopen()` (:151-152).
    fn reopen(_g: &mut Game) {}

    /// The options the RL env shows (DESIGN §6 item 6): by default the dialog's buttons.
    fn options(g: &Game, out: &mut Vec<OptionRow>) {
        dialog_options(g, out);
    }

    /// `Decisions.specialEvent`: a decision the class takes through its own clickable things
    /// instead of the dialog (the Wheel's spin button, Match and Keep's cards). It pushes the
    /// legal `opt i` indices and returns the kind; `None` leaves the dialog in charge.
    fn special_legal(_g: &Game, _push: &mut dyn FnMut(usize)) -> Option<DecisionKind> {
        None
    }

    /// Q: a pending R-GATE step of the class (Match and Keep's `waitTimer` between the second
    /// flip and its resolution; the Wheel's spin).
    fn gate_pending(_g: &Game) -> bool {
        false
    }

    /// The arena cards the class's fields hold (a curse made in the constructor, Match and
    /// Keep's board), for the canonical traversal (canonical_state.md §5: holders).
    fn held_cards(_g: &Game, _visit: &mut dyn FnMut(CardRef)) {}

    /// Not Java: the run-level determinizer's re-roll of the class's pre-rolled private state
    /// the screen has not shown (`crate::determinize`; docs/research/2026-10-04-stage3-design.md
    /// §1.7, §2.3 item 6), on the determinized streams, by the class's own generators: Dead
    /// Adventurer's search order, the Wheel's result at the spin button, Match and Keep's
    /// unrevealed board. Every other class pre-rolls nothing (its rolls happen at the click, on
    /// the streams the determinizer replaced): the default does nothing. A class with a hook
    /// sets [`EventClass::HIDDEN_PREROLL`] ([`determinize`] calls the hook only then).
    fn determinize(_g: &mut Game) {}

    /// [`EventClass::HIDDEN_PREROLL`] for the dispatcher ([`hidden_preroll`]); not overridden.
    fn hidden_preroll() -> bool {
        Self::HIDDEN_PREROLL
    }

    /// Not Java: whether [`EventClass::relabel`] rebuilds some page of the class. The state
    /// reader takes the class's dialog only then (`crate::canonical::load`'s scope: every other
    /// class's dialog is refused by name before anything is built), and [`relabel`] runs the
    /// hook only then, as [`EventClass::HIDDEN_PREROLL`] gates [`EventClass::determinize`].
    const RELABEL: bool = false;

    /// Not Java (the state reader, `crate::canonical::load`; notes/design.md "The reader takes an
    /// event's dialog"): what the canonical state leaves out of the event at the page it stands
    /// at, rebuilt on a game just loaded. The state holds each dialog button's `isDisabled` alone
    /// (canonical_state.md §6); the label and numbers the env shows ([`DialogOption::label`],
    /// [`DialogOption::params`]) and the class's port-only fields (`[rust_only]`, which load at
    /// their defaults) are rebuilt here, the way the page's own code wrote them: the hook
    /// rewrites `ev_mut(g).dialog.options` with [`EventDialog::add_option`] (labels, numbers
    /// and disabled flags), best through the very function the page's own code builds them with
    /// (one builder for `construct` or `buttonEffect` and `relabel`: no drift). It reads no
    /// stream (a page's rolls are in its fields or already shown).
    ///
    /// **What it may read.** The class's fields (loaded exactly), its screen field, and game
    /// values no input of the page can move: the ascension, the act and floor, the gold, the
    /// relics and the deck. A dialog's only inputs besides its buttons are the potion verbs, so
    /// HP, max HP and the potions can have moved since the page was built (a Fruit Juice, a Blood
    /// Potion, a discard). **A number the page computed inline from such a value** (not kept in
    /// a field: e.g. an A15 HP cost of `ceil(maxHealth * 0.05F)` read at the build) is never
    /// rebuilt silently: the page is refused (`Err`), or rebuilt from the value now and the hook
    /// returns [`Relabelled::LiveValue`], which the reader names in `Loaded::approximate`
    /// (`event.labels`: the number is the page's unless such a potion was drunk on it). A
    /// condition such a value decided may come from the state's disabled flags instead, which
    /// are checked.
    ///
    /// [`relabel`] then compares the rebuilt buttons with the state's (their count and each
    /// `disabled`): a difference refuses the state, never a guess. `Err(why)` refuses a page the
    /// class does not rebuild (the hook must refuse every page it has not been written and
    /// tested for); the default refuses all. A class that overrides it sets
    /// [`EventClass::RELABEL`]. Put it beside the class's [`EventClass::options`], each arm
    /// citing the Java lines it mirrors (the constructor's, a `buttonEffect` page's).
    fn relabel(_g: &mut Game) -> Result<Relabelled, &'static str> {
        Err("the class's dialog is not rebuilt")
    }

    /// Not Java (the state reader; [`relabel`] asks it before the hook of that name): the current
    /// page when it is one a card picker or a reward screen opens over: the label of its one
    /// button, and what the button before it opened (so the screen up is checked,
    /// `card_dialog`). `Ok(None)` for every other page.
    fn page_under(_g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok(None)
    }

    /// Not Java (the state reader): a decision under a hidden dialog (the Wheel's spin, Match and
    /// Keep's board), its port-only state rebuilt; false for a page that is no such decision.
    fn relabel_hidden(_g: &mut Game) -> Result<bool, &'static str> {
        Ok(false)
    }

    /// [`EventClass::RELABEL`] for the dispatcher ([`relabels`]); not overridden.
    fn relabels() -> bool {
        Self::RELABEL
    }

    /// Not Java (the state reader): whether the room stands before a hidden roll the class makes
    /// later in the room, so a load there names no gap for it (Colosseum: its first fight's potion
    /// roll, never shown, `crate::know`, is still to come at its pages before that fight). The
    /// default: none.
    fn hidden_roll_to_come(_g: &Game) -> bool {
        false
    }
}

/// `AbstractEvent` itself: the base bodies, for an event whose class is not in the list.
pub struct Base;

impl Registered for Base {}

impl EventClass for Base {
    const PORTED: bool = false;
    const TYPE: EventType = EventType::Room;
    type Fields = NoFields;

    fn new_data() -> EventData {
        EventData::None
    }

    fn construct(g: &mut Game) {
        crate::content_missing(g, "an event class outside the list");
    }

    fn button_effect(g: &mut Game, _button_pressed: i32) {
        crate::content_missing(g, "an event class outside the list");
    }
}

/// The list of event classes, grouped by directory (`exordium { … }`, `shrines { … }`, and
/// Neow's package `neow { … }`, `events::neow`). From each line `EventId::X => module::Class` it
/// derives: a compile-time check that `module::ID` is `EventId::X`; [`Registered`] for the
/// class; the [`EventData`] variant `X` holding the class's fields, and the class's accessors
/// `Class::f(g)` and `Class::f_mut(g)`; the class's row in [`CLASSES`] (so its declared fields
/// are in `canonical_fields.json`) and its arms in [`is_implemented`], [`dump_f`] and, through
/// `event_dispatch!`, in every dispatcher below.
macro_rules! event_classes {
    ($( $dir:ident { $( EventId::$id:ident => $m:ident :: $t:ident ),* $(,)? } )*) => {
        event_classes! { @emit ($) $( $( $id [$dir::$m::$t] ($dir::$m) )* )* }

        /// The directory of event `id`'s class in `events::` (`exordium`, `city`, `beyond`,
        /// `shrines`, `neow`; `""` outside the list): the family a class belongs to, for the
        /// state reader's tests.
        pub fn event_dir(id: EventId) -> &'static str {
            match id {
                $( $( EventId::$id => stringify!($dir), )* )*
                // Every `EventId` has a class (SpireHeart, the last, since the final act).
                #[allow(unreachable_patterns)]
                _ => "",
            }
        }
    };
    (@emit ($d:tt) $( $id:ident [$t:ty] ($($seg:ident)::+) )*) => {
        $( const _: () = assert!(
            matches!($($seg)::+::ID, EventId::$id),
            concat!("the class list pairs ", stringify!($id), " with a module whose ID differs")
        ); )*
        $( impl Registered for $t {} )*

        /// The private fields of an event object (canonical `f`): the variant of its class.
        #[derive(Clone, Debug, PartialEq)]
        pub enum EventData {
            None,
            $( $id(<$t as EventClass>::Fields), )*
        }

        $(
            impl $t {
                /// This class's fields of the current room's event.
                #[allow(dead_code)]
                pub fn f(g: &Game) -> &<$t as EventClass>::Fields {
                    match &ev(g).data {
                        EventData::$id(f) => f,
                        other => unreachable!(
                            concat!(stringify!($id), " event without its fields: {:?}"),
                            other
                        ),
                    }
                }

                /// This class's fields of the current room's event, to write.
                #[allow(dead_code)]
                pub fn f_mut(g: &mut Game) -> &mut <$t as EventClass>::Fields {
                    match &mut ev_mut(g).data {
                        EventData::$id(f) => f,
                        other => unreachable!(
                            concat!(stringify!($id), " event without its fields: {:?}"),
                            other
                        ),
                    }
                }
            }
        )*

        /// Every class of the list, in list order.
        pub const CLASSES: &[ClassInfo<EventId>] = &[
            $( ClassInfo {
                id: EventId::$id,
                ported: <$t as EventClass>::PORTED,
                fields: <<$t as EventClass>::Fields as JavaFields>::DECLS,
            }, )*
        ];

        /// Whether the engine implements an event class (the content gate of the event lists,
        /// DESIGN §7.8): its [`EventClass::PORTED`].
        pub fn is_implemented(id: EventId) -> bool {
            match id {
                $( EventId::$id => <$t as EventClass>::PORTED, )*
                // Every `EventId` has a class (SpireHeart, the last, since the final act).
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// `AbstractEvent.type` after the class's constructor.
        pub fn event_type(id: EventId) -> EventType {
            match id {
                $( EventId::$id => <$t as EventClass>::TYPE, )*
                // Every `EventId` has a class (SpireHeart, the last, since the final act).
                #[allow(unreachable_patterns)]
                _ => EventType::Room,
            }
        }

        /// Whether the engine has a class for the id (ported or not).
        pub fn is_listed(id: EventId) -> bool {
            match id {
                $( EventId::$id => true, )*
                // Every `EventId` has a class (SpireHeart, the last, since the final act).
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// The declared private fields of an event class (none for a class outside the list).
        pub fn declared_fields(id: EventId) -> &'static [crate::canonical::fields::FieldDecl] {
            match id {
                $( EventId::$id => <<$t as EventClass>::Fields as JavaFields>::DECLS, )*
                // Every `EventId` has a class (SpireHeart, the last, since the final act).
                #[allow(unreachable_patterns)]
                _ => &[],
            }
        }

        /// The canonical `f` object of an event's private fields.
        pub fn dump_f(d: &EventData, cx: &DumpCx<'_>) -> Value {
            match d {
                EventData::None => Value::obj::<&str>([]),
                $( EventData::$id(f) => f.dump(cx), )*
            }
        }

        /// The private fields of an event of class `id` from its canonical `f` object
        /// ([`JavaFields::load`]; the state reader, `crate::canonical::load`). The fields the
        /// port keeps beside the Java ones (`[rust_only]`, `[undeclared]`) start at their
        /// defaults: enough for an event that is over, not for one in progress.
        pub fn load_f(
            id: EventId,
            f: &Value,
            cx: &crate::canonical::load::LoadCx<'_>,
        ) -> Result<EventData, crate::canonical::load::LoadError> {
            match id {
                $( EventId::$id => Ok(EventData::$id(
                    <<$t as EventClass>::Fields as JavaFields>::load(f, cx)?,
                )), )*
                // Every `EventId` has a class (SpireHeart, the last, since the final act).
                #[allow(unreachable_patterns)]
                _ => Ok(EventData::None),
            }
        }

        /// Changes every private field ([`JavaFields::perturb`]; for the env's
        /// non-interference tests).
        pub fn perturb_f(d: &mut EventData) {
            match d {
                EventData::None => {}
                $( EventData::$id(f) => f.perturb(), )*
            }
        }

        /// Whether `d` is a value an event of class `id` may hold.
        pub fn data_matches(id: EventId, d: &EventData) -> bool {
            match d {
                EventData::None => !is_listed(id),
                $( EventData::$id(_) => id == EventId::$id, )*
            }
        }

        /// `event_dispatch!(id => hook(args…))`: calls `hook` of the class of `id` (the base
        /// bodies for an id outside the list).
        macro_rules! event_dispatch {
            ($d idv:expr => $d hook:ident ( $d ( $d a:expr ),* )) => {
                match $d idv {
                    $( EventId::$id => <$t as EventClass>::$d hook( $d ( $d a ),* ), )*
                    // Every `EventId` has a class (SpireHeart, the last, since the final act).
                    #[allow(unreachable_patterns)]
                    _ => <Base as EventClass>::$d hook( $d ( $d a ),* ),
                }
            };
        }
    };
}

event_classes! {
    neow {
        EventId::Neow => neow_event::NeowEvent,
    }
    exordium {
        EventId::BigFish => big_fish::BigFish,
        EventId::TheCleric => cleric::Cleric,
        EventId::DeadAdventurer => dead_adventurer::DeadAdventurer,
        EventId::GoldenIdol => golden_idol_event::GoldenIdolEvent,
        EventId::GoldenWing => golden_wing::GoldenWing,
        EventId::WorldOfGoop => goop_puddle::GoopPuddle,
        EventId::LivingWall => living_wall::LivingWall,
        EventId::Mushrooms => mushrooms::Mushrooms,
        EventId::ScrapOoze => scrap_ooze::ScrapOoze,
        EventId::ShiningLight => shining_light::ShiningLight,
        EventId::LiarsGame => sssserpent::Sssserpent,
    }
    shrines {
        EventId::AccursedBlacksmith => accursed_blacksmith::AccursedBlacksmith,
        EventId::BonfireElementals => bonfire::Bonfire,
        EventId::Designer => designer::Designer,
        EventId::Duplicator => duplicator::Duplicator,
        EventId::FaceTrader => face_trader::FaceTrader,
        EventId::FountainOfCleansing => fountain_of_curse_removal::FountainOfCurseRemoval,
        EventId::GoldenShrine => gold_shrine::GoldShrine,
        EventId::MatchAndKeep => gremlin_match_game::GremlinMatchGame,
        EventId::WheelOfChange => gremlin_wheel_game::GremlinWheelGame,
        EventId::Lab => lab::Lab,
        EventId::Nloth => nloth::Nloth,
        EventId::NoteForYourself => note_for_yourself::NoteForYourself,
        EventId::Purifier => purification_shrine::PurificationShrine,
        EventId::Transmorgrifier => transmogrifier::Transmogrifier,
        EventId::UpgradeShrine => upgrade_shrine::UpgradeShrine,
        EventId::WeMeetAgain => we_meet_again::WeMeetAgain,
        EventId::TheWomanInBlue => woman_in_blue::WomanInBlue,
    }
    city {
        EventId::Addict => addict::Addict,
        EventId::BackToBasics => back_to_basics::BackToBasics,
        EventId::Beggar => beggar::Beggar,
        EventId::Colosseum => colosseum::Colosseum,
        EventId::CursedTome => cursed_tome::CursedTome,
        EventId::DrugDealer => drug_dealer::DrugDealer,
        EventId::ForgottenAltar => forgotten_altar::ForgottenAltar,
        EventId::Ghosts => ghosts::Ghosts,
        EventId::KnowingSkull => knowing_skull::KnowingSkull,
        EventId::MaskedBandits => masked_bandits::MaskedBandits,
        EventId::Nest => nest::Nest,
        EventId::TheJoust => the_joust::TheJoust,
        EventId::TheLibrary => the_library::TheLibrary,
        EventId::TheMausoleum => the_mausoleum::TheMausoleum,
        EventId::Vampires => vampires::Vampires,
    }
    beyond {
        EventId::Falling => falling::Falling,
        EventId::MindBloom => mind_bloom::MindBloom,
        EventId::TheMoaiHead => moai_head::MoaiHead,
        EventId::MysteriousSphere => mysterious_sphere::MysteriousSphere,
        EventId::SecretPortal => secret_portal::SecretPortal,
        EventId::SensoryStone => sensory_stone::SensoryStone,
        EventId::SpireHeart => spire_heart::SpireHeart,
        EventId::TombOfLordRedMask => tomb_red_mask::TombRedMask,
        EventId::WindingHalls => winding_halls::WindingHalls,
    }
}

// ---------------------------------------------------------------------------------------------
// The current room's event.

/// The current room's event (a panic when the room has none: a porting bug).
pub fn ev(g: &Game) -> &EventState {
    g.room
        .event
        .as_deref()
        .expect("the current room has no event")
}

/// The current room's event, to write.
pub fn ev_mut(g: &mut Game) -> &mut EventState {
    g.room
        .event
        .as_deref_mut()
        .expect("the current room has no event")
}

/// `EventHelper.getEvent(key)` (J:helpers/EventHelper.java:230-342): `new X()`. The object with
/// its base fields and field initialisers becomes `room.event`, then the class's constructor body
/// runs ([`EventClass::construct`]). An id whose class is not ported stops the episode
/// (`content_missing`, DESIGN §4.12: never a substitution) and leaves the room without an event.
pub fn make_event(g: &mut Game, id: EventId) {
    if !is_implemented(id) {
        crate::content_missing(g, id.java_id());
        return;
    }
    construct_event(g, id);
}

/// `new X()` for a listed class, with no content gate: the object becomes `room.event` and its
/// constructor body runs. [`make_event`]'s second half, and the VictoryRoom's `new SpireHeart()`
/// (J:rooms/VictoryRoom.java:18-20), which no event list draws.
pub fn construct_event(g: &mut Game, id: EventId) {
    let data = event_dispatch!(id => new_data());
    debug_assert!(data_matches(id, &data), "{id:?}: new_data gave {data:?}");
    g.room.event = Some(Box::new(EventState::base(id, event_type(id), data)));
    event_dispatch!(id => construct(g));
}

/// `event.onEnterRoom()`.
pub fn on_enter_room(g: &mut Game) {
    if let Some(e) = &g.room.event {
        let id = e.id;
        event_dispatch!(id => on_enter_room(g));
    }
}

/// `event.updateDialog()` (J:events/AbstractEvent.java:82-85): both dialogs' `update()`; only the
/// event's own has buttons.
pub fn update_dialog(g: &mut Game) {
    if let Some(e) = g.room.event.as_deref_mut() {
        e.dialog.update();
    }
}

/// `event.update()`: `AbstractEvent.update()` (J:events/AbstractEvent.java:87-103) for a room
/// event, `AbstractImageEvent.update()` (J:events/AbstractImageEvent.java:28-47) for an image
/// event, then the class's own `update()` body ([`EventClass::update`], what follows its
/// `super.update()`).
pub fn update(g: &mut Game) {
    let Some(e) = g.room.event.as_deref_mut() else {
        return;
    };
    let id = e.id;
    let mut pressed = None;
    match e.kind {
        EventType::Room => {
            // :88-93 the timer: `roomEventText.show(body)` and `waitTimer = 0.0F` if hasDialog,
            // else it runs below zero for good.
            if e.wait_timer == WaitTimer::Pending {
                if e.has_dialog {
                    e.dialog.show();
                    e.wait_timer = WaitTimer::Zero;
                } else {
                    e.wait_timer = WaitTimer::Negative;
                }
            }
            // :94-98 panelAlpha: display
            // :100-102
            if !e.dialog.wait_for_input {
                pressed = Some(e.dialog.get_selected_option());
            }
        }
        EventType::Image => {
            // :29-46
            if !e.combat_time {
                e.has_focus = true;
                // EventBgParticle on MathUtils.randomBoolean(0.1F): cosmetic, unseeded
                if e.wait_timer == WaitTimer::Pending {
                    e.dialog.show();
                    e.wait_timer = WaitTimer::Zero;
                }
                if !e.dialog.wait_for_input {
                    pressed = Some(e.dialog.get_selected_option());
                }
            }
        }
    }
    if let Some(b) = pressed {
        button_effect(g, b);
    }
    if g.room.event.is_some() {
        event_dispatch!(id => update(g));
    }
}

/// `event.buttonEffect(buttonPressed)`.
pub fn button_effect(g: &mut Game, button_pressed: i32) {
    let id = ev(g).id;
    event_dispatch!(id => button_effect(g, button_pressed));
}

/// `event.reopen()`.
pub fn reopen(g: &mut Game) {
    let id = ev(g).id;
    event_dispatch!(id => reopen(g));
}

/// Q: the current event's pending gate (none without an event).
pub fn gate_pending(g: &Game) -> bool {
    match &g.room.event {
        Some(e) => {
            let id = e.id;
            event_dispatch!(id => gate_pending(g))
        }
        None => false,
    }
}

/// Not Java: the current event's [`EventClass::determinize`] (none without an event), for a
/// class that declares its hidden pre-rolls ([`EventClass::HIDDEN_PREROLL`]: the world marks
/// read the same flag, so a class cannot resample private state unmarked).
pub fn determinize(g: &mut Game) {
    if let Some(e) = &g.room.event {
        let id = e.id;
        if hidden_preroll(id) {
            event_dispatch!(id => determinize(g));
        }
    }
}

/// Not Java: whether event `id`'s class pre-rolls private state the determinizer resamples
/// ([`EventClass::HIDDEN_PREROLL`]).
pub fn hidden_preroll(id: EventId) -> bool {
    event_dispatch!(id => hidden_preroll())
}

/// Not Java: whether the state reader can rebuild a page of event `id`'s class
/// ([`EventClass::RELABEL`]).
pub fn relabels(id: EventId) -> bool {
    event_dispatch!(id => relabels())
}

/// Not Java (the state reader): the current event's [`EventClass::hidden_roll_to_come`]; false
/// without an event.
pub fn hidden_roll_to_come(g: &Game) -> bool {
    match g.room.event.as_deref() {
        Some(e) => {
            let id = e.id;
            event_dispatch!(id => hidden_roll_to_come(g))
        }
        None => false,
    }
}

/// Not Java (the state reader, `crate::canonical::load`): the current event's
/// [`EventClass::relabel`] on a game just loaded, checked against the state's buttons. Its
/// dialog must be shown (a hidden dialog's buttons are not in the state); the rebuilt buttons
/// must be the state's, as many and each disabled alike; `Err` says why not (the reader refuses
/// the state as unsupported). Nothing is done without an event.
pub fn relabel(g: &mut Game) -> Result<Relabelled, String> {
    let Some(e) = g.room.event.as_deref() else {
        return Ok(Relabelled::Exact);
    };
    let id = e.id;
    if !relabels(id) {
        return Err(format!(
            "{}: the class's dialog is not rebuilt",
            id.java_id()
        ));
    }
    if !e.dialog.show {
        let at = |why| format!("{}: {why}", id.java_id());
        if !g.ui.is_screen_up && event_dispatch!(id => relabel_hidden(g)).map_err(at)? {
            return Ok(Relabelled::Exact);
        }
        return Err(format!(
            "{}: a hidden dialog (its buttons are not in the state)",
            id.java_id()
        ));
    }
    let state: Vec<bool> = e.dialog.options.iter().map(|o| o.disabled).collect();
    ev_mut(g).dialog.options.clear();
    let at = |why| format!("{}: {why}", id.java_id());
    let said = if let Some((label, picker)) = event_dispatch!(id => page_under(g)).map_err(at)? {
        card_dialog::restore(g, label, picker).map_err(at)?;
        Relabelled::Exact
    } else {
        if g.ui.is_screen_up && !matches!(id, EventId::TheLibrary | EventId::Neow) {
            return Err(format!("{}: unknown picker over the dialog", id.java_id()));
        }
        event_dispatch!(id => relabel(g)).map_err(at)?
    };
    let rebuilt: Vec<bool> = ev(g).dialog.options.iter().map(|o| o.disabled).collect();
    if rebuilt != state {
        return Err(format!(
            "{}: the rebuilt dialog (disabled {rebuilt:?}) is not the state's ({state:?})",
            id.java_id()
        ));
    }
    Ok(said)
}

/// Not Java (the determinizer, `crate::determinize`; an `EventClass::determinize` hook calls it):
/// the monster group an event built before its fight (Dead Adventurer's elite at its FAIL page,
/// The Mushroom Lair on its second page, Masked Bandits' and Mysterious Sphere's at construction)
/// built again by `getEncounter(key)` on the determinized streams: its construction rolls (the HP
/// on `monsterHpRng`) are hidden until the fight shows them. The old monsters' lists are reused
/// (`MonsterGroup::recycle`); the spawn ordinals continue, as for any new group.
pub fn rebuild_hidden_encounter(g: &mut Game, key: EncounterId) {
    g.mons.recycle();
    crate::helpers::monster_helper::get_encounter(g, key);
}

/// The arena cards the current event holds (canonical traversal).
pub fn held_cards(g: &Game, visit: &mut dyn FnMut(CardRef)) {
    if let Some(e) = &g.room.event {
        let id = e.id;
        event_dispatch!(id => held_cards(g, visit));
    }
}

/// `showProceedScreen(bodyText)`: `AbstractEvent`'s (:141-146) and `AbstractImageEvent`'s
/// (:50-55) replace button 0 with the proceed label, drop the rest and set the **base**
/// `screenNum = 99`.
pub fn show_proceed_screen(g: &mut Game) {
    let e = ev_mut(g);
    e.dialog.update_option(0, PROCEED_LABEL, &[], false);
    e.dialog.clear_remaining_options();
    e.screen_num = 99;
}

/// `openMap()` (`AbstractEvent` :109-112, `AbstractImageEvent` :62-65): the room is COMPLETE and
/// the map screen opens (track B's screen; its stub here sets the screen).
pub fn open_map(g: &mut Game) {
    g.room.phase = RoomPhase::Complete;
    dungeon_map_screen::open(g, false);
}

/// `enterCombat()` (J:events/AbstractEvent.java:70-78): the room dialog cleared, phase COMBAT,
/// `monsters.init()` (the group `getEncounter` built), the combat-start gate (`AbstractRoom.
/// waitTimer = 0.1F`), `preBattlePrep()`, `hasFocus = false`, `roomEventText.hide()`.
pub fn enter_combat(g: &mut Game) {
    ev_mut(g).dialog.clear();
    g.room.phase = RoomPhase::Combat;
    monster_group::init(g);
    g.room.combat_start_pending = true;
    abstract_player::pre_battle_prep(g);
    let e = ev_mut(g);
    e.has_focus = false;
    e.dialog.hide();
}

/// `AbstractImageEvent.enterCombatFromImage()` (J:events/AbstractImageEvent.java:67-79): an image
/// event's fight in its own room (Colosseum, Mind Bloom): `smoked = false`, the player's
/// `isEscaping = false`, phase COMBAT, `monsters.init()` (the group the event's `getEncounter`
/// built), the combat-start gate (`AbstractRoom.waitTimer = 0.1F`), `preBattlePrep()`, `hasFocus
/// = false`, `GenericEventDialog.hide()` (the static: hides, keeps the buttons), `combatTime =
/// true`. The fade and the render scene are display.
pub fn enter_combat_from_image(g: &mut Game) {
    g.room.smoked = false;
    g.player.c.is_escaping = false;
    g.room.phase = RoomPhase::Combat;
    monster_group::init(g);
    g.room.combat_start_pending = true;
    abstract_player::pre_battle_prep(g);
    let e = ev_mut(g);
    e.has_focus = false;
    e.dialog.hide();
    // CardCrawlGame.fadeIn(1.5F), AbstractDungeon.rs = NORMAL: display
    e.combat_time = true;
}

/// `AbstractImageEvent.enterImageFromCombat()` (J:events/AbstractImageEvent.java:81-92), from an
/// image event's `reopen()` once its fight is over: phase EVENT, `isBattleOver = false`, the
/// group's list emptied (`monsters.monsters.clear()`: the same `MonsterGroup` object, so the
/// canonical orphan registry is not reset, canonical_state.md §5.4: unlike
/// `MonsterGroup::begin_group`, the combat epoch stays), the room's rewards cleared, `hasDialog`,
/// `hasFocus`, `combatTime = false`, `GenericEventDialog.show()`. The fade and the render scene
/// are display.
pub fn enter_image_from_combat(g: &mut Game) {
    g.room.phase = RoomPhase::Event;
    g.room.is_battle_over = false;
    g.mons.list.clear();
    g.room.rewards.clear();
    let e = ev_mut(g);
    e.has_dialog = true;
    e.has_focus = true;
    e.combat_time = false;
    e.dialog.show();
    // CardCrawlGame.fadeIn(1.5F), AbstractDungeon.rs = EVENT: display
}

/// `new X()` on a card class, or `CardLibrary.getCopy(id)` (J:helpers/CardLibrary.java:986-988): a
/// new card object no pile holds (an arena card), as the events make their curses and offers.
pub fn new_card(g: &mut Game, id: CardId) -> CardRef {
    let c = card_library::get_card_make_copy_in(g, id);
    g.cards.push(c)
}

/// `AbstractDungeon.getCard(rarity, rng)` for an event's or Neow's draw (`<pool>.getRandomCard(rng)`,
/// the site Java reports): `None` after stopping the episode where Java's `random(-1)` would throw
/// on an empty pool (only an O9 mask empties one).
pub fn get_card_or_stop(g: &mut Game, rarity: CardRarity, stream: Stream) -> Option<CardId> {
    let id = abstract_dungeon::get_card_on(g, rarity, stream, site!("CardGroup#getRandomCard"));
    if id.is_none() {
        crate::content_missing(g, "AbstractDungeon.getCard: an empty card pool");
    }
    id
}

/// `AbstractDungeon.effectList.add(new ShowCardAndObtainEffect(card, x, y))`.
pub fn obtain_in_effect_list(g: &mut Game, card: CardRef) {
    let e = show_card_and_obtain_effect::new(g, card);
    g.fx.list.push(e);
}

/// `AbstractDungeon.effectsQueue.add(new ShowCardAndObtainEffect(card, x, y))`.
pub fn obtain_in_effects_queue(g: &mut Game, card: CardRef) {
    let e = show_card_and_obtain_effect::new(g, card);
    g.fx.queue.push(e);
}

/// `AbstractDungeon.topLevelEffects.add(new ShowCardAndObtainEffect(card, x, y))`.
pub fn obtain_in_top_level(g: &mut Game, card: CardRef) {
    let e = show_card_and_obtain_effect::new(g, card);
    g.fx.top_level.push(e);
}

/// The master-deck grid's selection (`gridSelectScreen.selectedCards`, B's
/// [`crate::screens::grid_select_screen::GridSelectScreen::deck_selected`]: indices into
/// `player.master_deck` at the pick) resolved to the cards' `uid`s before any removal: Neow's
/// REMOVE_TWO and TRANSFORM_TWO remove `get(0)` then `get(1)` and the deck's indices shift after
/// the first removal (J:neow/NeowReward.java), so every event poll removes by uid.
pub fn deck_selected_uids(g: &Game) -> Vec<u32> {
    g.ui.grid
        .deck_selected
        .iter()
        .map(|&i| g.player.master_deck[i].uid)
        .collect()
}

/// `selectedCards.get(k)` of the master-deck grid as the card's `uid`.
pub fn deck_selected_uid(g: &Game, k: usize) -> u32 {
    g.player.master_deck[g.ui.grid.deck_selected[k]].uid
}

/// `CardGroup.getGroupWithoutBottledCards(masterDeck.getPurgeableCards())`, the group most events
/// open their purge or transform grid on.
pub fn purgeable_without_bottled(g: &Game) -> Vec<usize> {
    let p = card_group::master_deck_purgeable(g);
    card_group::without_bottled_cards(g, &p)
}

/// The rows of the current event's dialog ([`EventClass::options`]'s default).
pub fn dialog_options(g: &Game, out: &mut Vec<OptionRow>) {
    for o in &ev(g).dialog.options {
        let [a, b, c] = o.params;
        out.push(OptionRow {
            label: o.label,
            p: [a, b, c, 0],
            names: None,
            enabled: !o.disabled,
        });
    }
}

/// The options table of the current decision (empty without an event).
pub fn options(g: &Game, out: &mut Vec<OptionRow>) {
    out.clear();
    if let Some(e) = &g.room.event {
        let id = e.id;
        event_dispatch!(id => options(g, out));
    }
}

// ---------------------------------------------------------------------------------------------
// The NEOW, EVENT and MATCH_GAME decisions (DESIGN §4.11; the oracle's `Decisions.detect`:
// `r.event != null && (r.phase == EVENT || r.event.hasFocus)`, then `specialEvent`, then `event`).

/// D for the event decisions: the kind the current room's event exposes now, if any (a pending
/// click, an unshown dialog and a dialog with no enabled button give none). The legal `opt i`
/// list is [`legal`].
pub fn decision(g: &Game) -> Option<DecisionKind> {
    let e = g.room.event.as_deref()?;
    if !(g.room.phase == RoomPhase::Event || e.has_focus) {
        return None;
    }
    // A click injected at the previous decision and not yet consumed is part of that step.
    if e.click.is_some() || e.dialog.options.iter().any(|o| o.pressed) {
        return None;
    }
    let id = e.id;
    let mut any = false;
    if let Some(kind) = event_dispatch!(id => special_legal(g, &mut |_| any = true)) {
        return any.then_some(kind);
    }
    // `Decisions.event`: `waitTimer == 0`, the dialog shown and waiting, an enabled button.
    if !e.wait_timer_zero() || !e.dialog.show || !e.dialog.wait_for_input {
        return None;
    }
    if !e.dialog.options.iter().any(|o| !o.disabled) {
        return None;
    }
    Some(if g.room.class == RoomClass::NeowRoom {
        DecisionKind::Neow
    } else {
        DecisionKind::Event
    })
}

/// The legal `opt i` of the current event decision, in index order.
pub fn legal(g: &Game, mut push: impl FnMut(usize)) {
    let Some(e) = g.room.event.as_deref() else {
        return;
    };
    let id = e.id;
    if event_dispatch!(id => special_legal(g, &mut |i| push(i))).is_some() {
        return;
    }
    for (i, o) in e.dialog.options.iter().enumerate() {
        if !o.disabled {
            push(i);
        }
    }
}

/// `opt i` applied: the i-th button's `pressed = true` (the oracle's `b.pressed = true`), or the
/// special event's click.
pub fn apply_opt(g: &mut Game, i: usize) {
    let id = ev(g).id;
    let special = event_dispatch!(id => special_legal(g, &mut |_| {})).is_some();
    let e = ev_mut(g);
    if special {
        e.click = Some(i);
    } else {
        e.dialog.options[i].pressed = true;
    }
}

// ---------------------------------------------------------------------------------------------
// `AbstractDungeon.generateEvent` and friends (:1998-2127), on the generator passed in (the `?`
// room's throw-away duplicate of `eventRng`, labelled for the trace).

/// `AbstractDungeon.shrineChance` (:218).
pub const SHRINE_CHANCE: f32 = 0.25;

/// The dungeon's `id` by act (`Exordium`, `TheCity`, `TheBeyond`; `TheEnding` is Act 4).
fn dungeon_id(g: &Game) -> &'static str {
    match g.act_num {
        1 => "Exordium",
        2 => "TheCity",
        3 => "TheBeyond",
        _ => "TheEnding",
    }
}

/// `generateEvent(rng)` (:1998-2014): a shrine with `shrineChance` while any shrine or special
/// event is left (else an event); otherwise an event, falling back to a shrine. "No events or
/// shrines left" returns null: the room then has no event (a stop here, DESIGN §7.8: only a
/// masked run that has consumed every event can get here; the mask's pool rule keeps the first
/// `?` room's, `ContentMask::pool_problems` rule 6).
pub fn generate_event(g: &mut Game, rng: &mut StsRandom) {
    let roll = draw::random_f_range_labelled(
        g,
        rng,
        draw::EVENT_DUP_ON_PLAYER_ENTRY,
        1.0,
        site!("AbstractDungeon#generateEvent"),
    );
    if roll < SHRINE_CHANCE {
        if !g.shrine_list.is_empty() || !g.special_one_time_event_list.is_empty() {
            get_shrine(g, rng);
            return;
        }
        if !g.event_list.is_empty() {
            get_event(g, rng);
            return;
        }
        crate::content_missing(g, "generateEvent: no events or shrines left");
    } else {
        // `retVal == null ? getShrine(rng) : retVal`: `getEvent` returns null only for a key
        // `EventHelper.getEvent` has no case for, and every key of the lists has one.
        get_event(g, rng);
    }
}

/// The state `getShrine`'s and `getEvent`'s conditions read beyond the player's max HP, relics
/// and deck (:2016-2127): the dungeon's `id`, `floorNum`, `currMapNode.y`, the player's gold and
/// HP. At the pick it is the game's own ([`EventSight::now`]); [`crate::next_rooms`] projects it
/// to the `?` room the player would enter next (the floor after this one, the next row, the gold
/// the room entry's relics add and Bloody Idol's heals on it), so the bag's conditions are the
/// pick's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventSight {
    /// `AbstractDungeon.id` ("Exordium", "TheCity", "TheBeyond", "TheEnding").
    pub act: &'static str,
    /// `AbstractDungeon.floorNum`.
    pub floor_num: i32,
    /// `currMapNode.y` (`currMapNode != null`: always, here).
    pub node_y: i32,
    /// `player.gold`.
    pub gold: i32,
    /// `player.currentHealth`.
    pub hp: i32,
}

impl EventSight {
    /// The game's own state at the pick.
    pub fn now(g: &Game) -> EventSight {
        EventSight {
            act: dungeon_id(g),
            floor_num: g.floor_num,
            node_y: g.curr_map_node.1,
            gold: g.player.c.gold,
            hp: g.player.c.hp,
        }
    }
}

/// `getShrine`'s condition on special one-time event `e` (:2022-2070), on `s` and the player.
pub fn special_event_allowed(g: &Game, e: EventId, s: &EventSight) -> bool {
    let act = s.act;
    match e {
        EventId::FountainOfCleansing => abstract_player::is_cursed(g),
        EventId::Designer => (act == "TheCity" || act == "TheBeyond") && s.gold >= 75,
        EventId::Duplicator => act == "TheCity" || act == "TheBeyond",
        EventId::FaceTrader => act == "TheCity" || act == "Exordium",
        EventId::KnowingSkull => act == "TheCity" && s.hp > 12,
        // `(id.equals("TheCity") || id.equals("TheCity"))`: the game's own repetition.
        EventId::Nloth => act == "TheCity" && g.player.relics.len() >= 2,
        EventId::TheJoust => act == "TheCity" && s.gold >= 50,
        EventId::TheWomanInBlue => s.gold >= 50,
        // `CardCrawlGame.playtime >= 800.0F`: pinned true (R-PORTAL, DESIGN §4.12).
        EventId::SecretPortal => act == "TheBeyond",
        _ => true,
    }
}

/// `getEvent`'s condition on event `e` of the event list (:2084-2117), on `s` and the player.
pub fn event_allowed(g: &Game, e: EventId, s: &EventSight) -> bool {
    match e {
        EventId::DeadAdventurer | EventId::Mushrooms => s.floor_num > 6,
        // `hasRelic("Golden Idol") || !((float)currentHealth / maxHealth > 0.5F)`
        EventId::TheMoaiHead => {
            let ratio = (s.hp as f32) / (g.player.c.max_hp as f32);
            abstract_player::has_relic(g, RelicId::GoldenIdol)
                || ratio.partial_cmp(&0.5) != Some(std::cmp::Ordering::Greater)
        }
        EventId::TheCleric => s.gold >= 35,
        EventId::Beggar => s.gold >= 75,
        // `currMapNode != null && currMapNode.y > map.size() / 2`: 15 rows.
        EventId::Colosseum => s.node_y > 15 / 2,
        _ => true,
    }
}

/// `getShrine(rng)` (:2016-2077): the shrine list plus the special one-time events whose
/// condition holds ([`special_event_allowed`]), one picked on `rng.random(size - 1)`, removed
/// from both lists, constructed.
pub fn get_shrine(g: &mut Game, rng: &mut StsRandom) {
    let sight = EventSight::now(g);
    let mut tmp: Vec<EventId> = g.shrine_list.clone();
    for &e in &g.special_one_time_event_list {
        if special_event_allowed(g, e, &sight) {
            tmp.push(e);
        }
    }
    if tmp.is_empty() {
        // `tmp.get(rng.random(-1))` throws in Java: no shrine or eligible one-time event left.
        // The full Act-1 lists hold 11 keys eligible in every state, so only a masked run that
        // consumed every allowed one gets here (an O9 mask must keep one of them,
        // `ContentMask::pool_problems` rule 6); the engine stops UNIMPLEMENTED (DESIGN §7.8).
        // The oracle has no such outcome (it throws), and lockstep stops at the engine's
        // UNIMPLEMENTED first (an engine failure "by unimplemented", never a divergence).
        crate::content_missing(
            g,
            "AbstractDungeon.generateEvent/getShrine: no shrine or event left",
        );
        return;
    }
    let k = draw::random_labelled(
        g,
        rng,
        draw::EVENT_DUP_ON_PLAYER_ENTRY,
        tmp.len() as i32 - 1,
        site!("AbstractDungeon#getShrine"),
    );
    let key = tmp[k as usize];
    g.shrine_list.retain(|&e| e != key);
    g.special_one_time_event_list.retain(|&e| e != key);
    make_event(g, key);
}

/// `getEvent(rng)` (:2079-2127): the event list filtered by the per-event conditions
/// ([`event_allowed`]); empty → `getShrine`; else one picked on `rng.random(size - 1)`, removed,
/// constructed. Returns whether an event (not a shrine) was picked.
pub fn get_event(g: &mut Game, rng: &mut StsRandom) -> bool {
    let sight = EventSight::now(g);
    let mut tmp: Vec<EventId> = Vec::with_capacity(g.event_list.len());
    for &e in &g.event_list {
        if event_allowed(g, e, &sight) {
            tmp.push(e);
        }
    }
    if tmp.is_empty() {
        get_shrine(g, rng);
        return false;
    }
    let k = draw::random_labelled(
        g,
        rng,
        draw::EVENT_DUP_ON_PLAYER_ENTRY,
        tmp.len() as i32 - 1,
        site!("AbstractDungeon#getEvent"),
    );
    let key = tmp[k as usize];
    g.event_list.retain(|&e| e != key);
    make_event(g, key);
    true
}

// ---------------------------------------------------------------------------------------------
// The canonical record (`room.event`, canonical format 2, track F reconciles the shape).

/// The `room.event` record: the class, the base fields, the dialog and the class's `f`.
pub fn dump(e: &EventState, cx: &DumpCx<'_>) -> Value {
    debug_assert!(
        data_matches(e.id, &e.data),
        "event f does not match its declaration: {:?} holds {:?}",
        e.id,
        e.data
    );
    // The event record of canonical_state.md §6 (the oracle's `Canon.event`): the base fields,
    // `optionsSelected` (always empty: `AbstractEvent.logInput` has no caller in the game),
    // `dialog_options` (`isDisabled` per button of the live dialog's option list, `[]` while the
    // dialog is not shown) and the class's declared `f`. `waitTimer` is a timer (never dumped),
    // the dialog's `show`/`waitForInput` are encoded by `dialog_options`, `selectedOption` is
    // consumed within the frame that sets it.
    let dialog_options = if e.dialog.show {
        Value::Arr(
            e.dialog
                .options
                .iter()
                .map(|o| Value::Bool(o.disabled))
                .collect(),
        )
    } else {
        Value::Arr(Vec::new())
    };
    Value::obj([
        ("class", Value::str(e.java_class())),
        ("combat_time", Value::Bool(e.combat_time)),
        ("dialog_options", dialog_options),
        ("f", dump_f(&e.data, cx)),
        ("has_dialog", Value::Bool(e.has_dialog)),
        ("has_focus", Value::Bool(e.has_focus)),
        ("no_cards_in_rewards", Value::Bool(e.no_cards_in_rewards)),
        ("options_selected", Value::Arr(Vec::new())),
        ("screen_num", Value::Int(e.screen_num as i64)),
    ])
}
