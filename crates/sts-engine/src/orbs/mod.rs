//! Java: com/megacrit/cardcrawl/orbs/AbstractOrb.java, orbs/EmptyOrbSlot.java — the orb value
//! ([`Orb`]: an orb object's logic fields, :24-29), the player's slot list ([`OrbSlots`]:
//! `AbstractPlayer.orbs`, J:characters/AbstractPlayer.java:132), the channel history
//! ([`OrbCounts`]: `GameActionManager.orbsChanneledThisCombat` / `orbsChanneledThisTurn`,
//! J:actions/GameActionManager.java:48-49), the class trait ([`OrbClass`]: one method per
//! `AbstractOrb` method the orb classes override, whose default is the base body) and one
//! dispatcher per hook, with `new X()` by id ([`new`]).
//!
//! **Adding a class** is its file (`impl OrbClass for …`), its `pub mod` line and its line in
//! [`orb_classes!`]'s list below; the list derives everything else ([`new`], [`is_listed`],
//! [`is_implemented`], every dispatcher's arm, the class's entry in `canonical_fields.json`).
//! `EmptyOrbSlot` is the family's [`Base`], in core, and has no line. Core code never names an
//! orb class: it compares [`OrbId`]s (Dark Core's `instanceof Dark`) and builds by id.
//!
//! An orb is addressed by its slot, its index in `player.orbs`: every Java caller of a hook
//! that acts on the game reaches the orb through the list (`orbs.get(0).onEvoke()`,
//! J:characters/AbstractPlayer.java:2506; `for (AbstractOrb o : this.orbs)`, :2671-2673). The
//! two hooks that only rewrite the orb's own amounts (`updateDescription`, `applyFocus`) take
//! the orb value, because a constructor runs them on an orb that is in no slot yet
//! (J:orbs/Lightning.java:43).
//!
//! The family is the multi-character port's step S6b; the callers are step S10's: the player's
//! orb methods (`characters::abstract_player`: channel, evoke, the turn triggers), the core
//! orb actions (`actions::defect`), the Focus refresh when a power changes
//! (`AbstractDungeon.onModifyPower`, `RemoveSpecificPowerAction`) and orb damage
//! ([`apply_lock_on`], `DamageInfo.createDamageMatrix`'s three-argument form).
//!
//! **An orb whose class is not ported never reaches a slot**: core builds by id through
//! [`try_new`] and `channelOrb` passes [`content_gate`], which stop the episode naming the class,
//! so no dispatcher below is ever called on a stub (whose bodies are `todo!`).
//!
//! **An orb is a value** where Java has an object. An action that holds one (`ChannelAction`,
//! `RedoAction`, `LightningOrbPassiveAction`) holds a copy: it is the object exactly while
//! nothing changes the orb in its slot after the copy was taken (the Focus refresh rewrites a
//! slotted orb's amounts, `Dark.onEndOfTurn` its evoke amount). `actions::defect::channel_action`
//! says why that holds for every Java caller; a holder for which it did not would refresh its
//! copy where the slot's orb changes.

pub mod dark;
pub mod frost;
pub mod lightning;
pub mod plasma;

use std::fmt;

use crate::canonical::fields::{ClassInfo, JavaFields, NoFields};
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ids::{OrbId, PowerId};

/// The most orb slots a player has: `increaseMaxOrbSlots` does nothing at `maxOrbs == 10`
/// (J:characters/AbstractPlayer.java:2633), every caller but `preBattlePrep` adds one slot
/// (`IncreaseMaxOrbAction`, J:actions/defect/IncreaseMaxOrbAction.java:18), and `preBattlePrep`
/// adds `masterMaxOrbs` to an empty list (:1804-1806: 3 for the Defect, else 0).
pub const MAX_ORBS: usize = 10;

/// One orb object's logic state (J:orbs/AbstractOrb.java:24-29): its class and the four
/// amounts. The rest of `AbstractOrb` (:22-23, :25, :30-47) is text, position, image and
/// animation. An `EmptyOrbSlot` is [`Orb::EMPTY`]: its amounts stay 0 (nothing calls
/// `applyFocus` on one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Orb {
    /// The orb's class. Java's `ID` field is the class's `ORB_ID`, except that `new
    /// EmptyOrbSlot()` leaves it null (J:orbs/EmptyOrbSlot.java:27-34; the two-argument
    /// constructor sets `"Empty"`, :16-25): the one reader of an empty slot's `ID` treats null
    /// and `"Empty"` alike (J:actions/defect/CompileDriverAction.java:21), so the class is the
    /// state.
    pub id: OrbId,
    /// `evokeAmount`.
    pub evoke_amount: i32,
    /// `passiveAmount`.
    pub passive_amount: i32,
    /// `baseEvokeAmount`.
    pub base_evoke_amount: i32,
    /// `basePassiveAmount`.
    pub base_passive_amount: i32,
}

impl Orb {
    /// `new EmptyOrbSlot()`.
    pub const EMPTY: Orb = Orb {
        id: OrbId::Empty,
        evoke_amount: 0,
        passive_amount: 0,
        base_evoke_amount: 0,
        base_passive_amount: 0,
    };

    /// `orb instanceof EmptyOrbSlot`.
    pub const fn is_empty_slot(&self) -> bool {
        matches!(self.id, OrbId::Empty)
    }
}

/// `AbstractPlayer.orbs`: the slots in list order, each an orb or an `EmptyOrbSlot`. A fixed
/// array of [`MAX_ORBS`] and a length, so no orb operation allocates. The length is not
/// `maxOrbs`: `resetPlayer` clears the list and leaves `maxOrbs`
/// (J:dungeons/AbstractDungeon.java:1768), so the two are separate fields of the player.
///
/// The value is its slots: equality and `Debug` see `slots[..len]` alone, so whatever the unused
/// entries hold, a list of length 0 is the Ironclad's "no slots". That is what a zeroed value
/// is too (length 0; `OrbId::Empty` is not the enum's index 0, and no code relies on it).
#[derive(Clone, Copy)]
pub struct OrbSlots {
    len: u8,
    slots: [Orb; MAX_ORBS],
}

impl OrbSlots {
    /// `new ArrayList<>()`: no slots.
    pub const fn new() -> OrbSlots {
        OrbSlots {
            len: 0,
            slots: [Orb::EMPTY; MAX_ORBS],
        }
    }

    /// `orbs.size()`.
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// `orbs.isEmpty()`.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn as_slice(&self) -> &[Orb] {
        &self.slots[..self.len as usize]
    }

    pub fn as_mut_slice(&mut self) -> &mut [Orb] {
        &mut self.slots[..self.len as usize]
    }

    /// `orbs.clear()`.
    pub fn clear(&mut self) {
        self.len = 0;
        self.slots = [Orb::EMPTY; MAX_ORBS];
    }

    /// `orbs.add(orb)`. Panics past [`MAX_ORBS`] slots, which no Java path reaches (the
    /// constant's docs).
    pub fn push(&mut self, orb: Orb) {
        assert!(
            (self.len as usize) < MAX_ORBS,
            "an eleventh orb slot (J:characters/AbstractPlayer.java:2633 caps maxOrbs at 10)"
        );
        self.slots[self.len as usize] = orb;
        self.len += 1;
    }

    /// `orbs.remove(orbs.size() - 1)`: the last slot, if there is one.
    pub fn pop(&mut self) -> Option<Orb> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(std::mem::replace(
            &mut self.slots[self.len as usize],
            Orb::EMPTY,
        ))
    }
}

impl Default for OrbSlots {
    fn default() -> Self {
        OrbSlots::new()
    }
}

impl PartialEq for OrbSlots {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for OrbSlots {}

impl fmt::Debug for OrbSlots {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

/// `applyFocus()` (:77-87), the base body: with Focus, and for every orb but Plasma, the passive
/// and the evoke amount are the base amounts plus Focus's, floored at 0; else the base amounts.
/// (`this.ID.equals("Plasma")`: an `EmptyOrbSlot`'s null `ID` never gets here, nothing calls
/// `applyFocus` on one.)
pub fn apply_focus_base(g: &Game, orb: &mut Orb) {
    match creature::get_power(g, Creature::Player, PowerId::Focus) {
        Some(power) if orb.id != OrbId::Plasma => {
            let amount = g.powers[power].amount;
            orb.passive_amount = orb.base_passive_amount.wrapping_add(amount).max(0);
            orb.evoke_amount = orb.base_evoke_amount.wrapping_add(amount).max(0);
        }
        _ => {
            orb.passive_amount = orb.base_passive_amount;
            orb.evoke_amount = orb.base_evoke_amount;
        }
    }
}

/// `AbstractOrb.applyLockOn(target, dmg)` (:88-95): half again as much damage to a target with
/// Lock-On (`target.hasPower("Lockon")`, read by id), `(int)(retVal * 1.5F)`: the int widened
/// to float, one float32 multiplication, truncated towards zero.
pub fn apply_lock_on(g: &Game, target: Creature, dmg: i32) -> i32 {
    let mut ret_val = dmg;
    if creature::has_power(g, target, PowerId::Lockon) {
        ret_val = (ret_val as f32 * 1.5_f32) as i32;
    }
    ret_val
}

/// The family's content gate: whether the engine implements the class of `id`. If not, the
/// episode stops `Unimplemented` naming the class (`orbs.Dark`, …) and the caller returns at
/// once, before the orb is built or any of its hooks runs (a stub's bodies are `todo!`).
pub fn content_gate(g: &mut Game, id: OrbId) -> bool {
    if is_implemented(id) {
        true
    } else {
        crate::content_missing(g, id.java_class());
        false
    }
}

/// [`new`] behind the family's content gate: `None`, with the episode stopped naming the class,
/// when the class of `id` is not ported. Core code that builds an orb by id uses this form; a
/// ported leaf class, which builds only ported orbs (docs/PORTING.md step 7), may use [`new`].
pub fn try_new(g: &mut Game, id: OrbId) -> Option<Orb> {
    if content_gate(g, id) {
        Some(new(g, id))
    } else {
        None
    }
}

/// `AbstractOrb.getRandomOrb(useCardRng)` (:62-69): a list of `new Dark()`, `new Frost()`,
/// `new Lightning()`, `new Plasma()`, in that order, and the one at
/// `cardRandomRng.random(orbs.size() - 1)`. All four are built before the draw (each applies
/// Focus in its constructor; their own draws are on the unseeded `MathUtils`, render), so a
/// class that is not ported stops the episode before the draw: `None`, and the caller returns
/// at once. Core builds the four by id.
///
/// `useCardRng == false` draws on the unseeded `MathUtils.random` (:68), which the engine does
/// not have; the two callers pass `true` (J:cards/blue/Chaos.java:36,39), so that branch stops
/// the episode.
pub fn get_random_orb(g: &mut Game, use_card_rng: bool) -> Option<Orb> {
    const ORDER: [OrbId; 4] = [OrbId::Dark, OrbId::Frost, OrbId::Lightning, OrbId::Plasma];
    let mut orbs = [Orb::EMPTY; ORDER.len()];
    for (orb, id) in orbs.iter_mut().zip(ORDER) {
        *orb = try_new(g, id)?;
    }
    if use_card_rng {
        let i = crate::rng!(
            g,
            CardRandomRng.random(orbs.len() as i32 - 1),
            crate::site!("AbstractOrb#getRandomOrb")
        );
        Some(orbs[i as usize])
    } else {
        crate::content_missing(
            g,
            "AbstractOrb.getRandomOrb(false): MathUtils.random, an unseeded stream",
        );
        None
    }
}

/// Implemented by [`orb_classes!`] for the classes of its list, so a class file without its
/// line there does not compile.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not in the list of `orb_classes!`",
    label = "add `OrbId::… => module::{Self}` to the list in orbs/mod.rs",
    note = "registering a class is its `pub mod` line and its line in the family's list"
)]
pub trait Registered {}

/// One orb class: the `AbstractOrb` methods the orb classes override (argument `slot` is the
/// orb's index in `player.orbs`). Each default is the base body (J:orbs/AbstractOrb.java); a
/// class overrides what its Java class overrides. Private helpers are free functions of the
/// class's module.
pub trait OrbClass: Registered {
    /// Content registration: whether the class and everything it creates (actions, powers) is
    /// ported.
    const PORTED: bool;
    /// The class's private instance fields ([`java_fields!`](crate::java_fields)), or
    /// [`NoFields`]. Every orb class says `NoFields`: the four classes' own fields are render
    /// state (animation timers, sprite flips: the oracle gate's `UNDECLARED_ALLOWED`), and an
    /// [`Orb`] value has no storage for more than the base class's amounts, so the list
    /// refuses a class that declares one.
    type Fields: JavaFields;

    /// The class's constructor (`new Lightning()` and the like): an orb with the class's id
    /// and base amounts, after the `updateDescription()` the constructor ends in (which
    /// applies the player's Focus). [`new`] builds a class by its id.
    fn construct(g: &Game) -> Orb;

    /// `updateDescription()` (:58, abstract): logic for an orb, since each of the four classes
    /// calls `applyFocus()` in it; the text it then writes is not ported. `EmptyOrbSlot`'s is
    /// text alone (J:orbs/EmptyOrbSlot.java:37-39).
    fn update_description(_g: &Game, _orb: &mut Orb) {}

    /// `onEvoke()` (:60, abstract; `EmptyOrbSlot`'s is empty, J:orbs/EmptyOrbSlot.java:42-43).
    fn on_evoke(_g: &mut Game, _slot: usize) {}

    /// `onStartOfTurn()` (:71-72).
    fn on_start_of_turn(_g: &mut Game, _slot: usize) {}

    /// `onEndOfTurn()` (:74-75).
    fn on_end_of_turn(_g: &mut Game, _slot: usize) {}

    /// `applyFocus()` (:77-87).
    fn apply_focus(g: &Game, orb: &mut Orb) {
        apply_focus_base(g, orb);
    }

    /// `triggerEvokeAnimation()` (:167-168): a sound and a cosmetic effect in each of the four
    /// classes, so a port's body is a comment; the hook is here so that no stub carries an
    /// `unwired!` line for it.
    fn trigger_evoke_animation(_g: &mut Game, _slot: usize) {}

    /// `makeCopy()` (:97, abstract): `return new X();` in every class, the default.
    fn make_copy(g: &Game) -> Orb {
        Self::construct(g)
    }
}

/// `EmptyOrbSlot`, the family's base class in core, and the base bodies for an orb whose class
/// is not in the list.
pub struct Base;

impl Registered for Base {}

impl OrbClass for Base {
    const PORTED: bool = false;
    type Fields = NoFields;

    /// `new EmptyOrbSlot()` (J:orbs/EmptyOrbSlot.java:27-34): `evokeAmount = 0`; the rest is
    /// text and position.
    fn construct(_g: &Game) -> Orb {
        Orb::EMPTY
    }
}

/// The list of orb classes. From each line `OrbId::X => module::Class` it derives: a
/// compile-time check that `module::ID` is `OrbId::X` and that the class declares no field;
/// [`Registered`] for the class; the class's row in [`CLASSES`] (its entry in
/// `canonical_fields.json`) and its arms in [`new`], [`is_listed`], [`is_implemented`] and,
/// through `orb_dispatch!`, in every dispatcher below.
macro_rules! orb_classes {
    ($( OrbId::$id:ident => $m:ident :: $t:ident ),* $(,)?) => {
        orb_classes! { @emit ($) $( $id [$m::$t] ($m) )* }
    };
    (@emit ($d:tt) $( $id:ident [$t:ty] ($($seg:ident)::+) )*) => {
        $( const _: () = assert!(
            matches!($($seg)::+::ID, OrbId::$id),
            concat!("the class list pairs ", stringify!($id), " with a module whose ID differs")
        ); )*
        $( const _: () = assert!(
            <<$t as OrbClass>::Fields as JavaFields>::DECLS.is_empty(),
            concat!(
                "the orb class ", stringify!($id), " declares a field: an orb value holds the \
                 base class's amounts alone (orbs::Orb) and both dumps write its `f` empty"
            )
        ); )*
        $( impl Registered for $t {} )*

        /// Every class of the list, in list order.
        pub const CLASSES: &[ClassInfo<OrbId>] = &[
            $( ClassInfo {
                id: OrbId::$id,
                ported: <$t as OrbClass>::PORTED,
                fields: <<$t as OrbClass>::Fields as JavaFields>::DECLS,
            }, )*
        ];

        /// Whether `canonical_fields` covers an orb's class, so that its record's `f` is `{}`
        /// and not `null` (canonical_state.md §9.4, §13): a class of the list, ported or not
        /// ([`CLASSES`]), and `EmptyOrbSlot`, the family's base class in core, which both
        /// writers give `{}` without a class entry.
        pub fn is_listed(id: OrbId) -> bool {
            match id {
                OrbId::Empty => true,
                $( OrbId::$id => true, )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// Whether the engine implements an orb class: its [`OrbClass::PORTED`]; an
        /// `EmptyOrbSlot` is core.
        pub fn is_implemented(id: OrbId) -> bool {
            match id {
                OrbId::Empty => true,
                $( OrbId::$id => <$t as OrbClass>::PORTED, )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// A new orb object of class `id` (`new Dark()`, …, `new EmptyOrbSlot()`): the
        /// class's [`OrbClass::construct`]. Panics for an id without a class in the list:
        /// nothing but a registered class is ever built.
        pub fn new(g: &Game, id: OrbId) -> Orb {
            match id {
                OrbId::Empty => <Base as OrbClass>::construct(g),
                $( OrbId::$id => <$t as OrbClass>::construct(g), )*
                #[allow(unreachable_patterns)]
                other => panic!("orbs::new: {other:?} has no class in `orb_classes!`"),
            }
        }

        /// `orb_dispatch!(id => hook(args…))`: calls `hook` of the class of `id` (the base
        /// bodies, `EmptyOrbSlot`'s, for an id outside the list).
        macro_rules! orb_dispatch {
            ($d idv:expr => $d hook:ident ( $d ( $d a:expr ),* )) => {
                match $d idv {
                    $( OrbId::$id => <$t as OrbClass>::$d hook( $d ( $d a ),* ), )*
                    #[allow(unreachable_patterns)]
                    _ => <Base as OrbClass>::$d hook( $d ( $d a ),* ),
                }
            };
        }
    };
}

orb_classes! {
    OrbId::Dark => dark::Dark,
    OrbId::Frost => frost::Frost,
    OrbId::Lightning => lightning::Lightning,
    OrbId::Plasma => plasma::Plasma,
}

// ---------------------------------------------------------------------------------------------
// Hook dispatchers: each calls the hook of the orb's class. Argument `slot` is the orb's index
// in `player.orbs`; the `_of` forms take an orb value that is in no slot (a constructor's, an
// action's copy).

/// The class of the orb in slot `slot`.
fn id_at(g: &Game, slot: usize) -> OrbId {
    g.player.orbs.as_slice()[slot].id
}

/// `orb.makeCopy()`: a new orb of `orb`'s class.
pub fn make_copy(g: &Game, orb: &Orb) -> Orb {
    orb_dispatch!(orb.id => make_copy(g))
}

/// `orb.updateDescription()` on an orb value.
pub fn update_description_of(g: &Game, orb: &mut Orb) {
    orb_dispatch!(orb.id => update_description(g, orb))
}

/// `orbs.get(slot).updateDescription()`.
pub fn update_description(g: &mut Game, slot: usize) {
    let mut orb = g.player.orbs.as_slice()[slot];
    update_description_of(g, &mut orb);
    g.player.orbs.as_mut_slice()[slot] = orb;
}

/// `orb.applyFocus()` on an orb value.
pub fn apply_focus_of(g: &Game, orb: &mut Orb) {
    orb_dispatch!(orb.id => apply_focus(g, orb))
}

/// `orbs.get(slot).applyFocus()`.
pub fn apply_focus(g: &mut Game, slot: usize) {
    let mut orb = g.player.orbs.as_slice()[slot];
    apply_focus_of(g, &mut orb);
    g.player.orbs.as_mut_slice()[slot] = orb;
}

/// `orbs.get(slot).onEvoke()`.
pub fn on_evoke(g: &mut Game, slot: usize) {
    orb_dispatch!(id_at(g, slot) => on_evoke(g, slot))
}

/// `orbs.get(slot).onStartOfTurn()`.
pub fn on_start_of_turn(g: &mut Game, slot: usize) {
    orb_dispatch!(id_at(g, slot) => on_start_of_turn(g, slot))
}

/// `orbs.get(slot).onEndOfTurn()`.
pub fn on_end_of_turn(g: &mut Game, slot: usize) {
    orb_dispatch!(id_at(g, slot) => on_end_of_turn(g, slot))
}

/// `orbs.get(slot).triggerEvokeAnimation()`.
pub fn trigger_evoke_animation(g: &mut Game, slot: usize) {
    orb_dispatch!(id_at(g, slot) => trigger_evoke_animation(g, slot))
}

/// `GameActionManager.orbsChanneledThisCombat` / `orbsChanneledThisTurn`
/// (J:actions/GameActionManager.java:48-49): Java keeps the channelled orb objects in an
/// unbounded list; every reader counts the list's orbs of one class (`o instanceof Frost`,
/// J:cards/blue/Blizzard.java:43,64; `instanceof Lightning`, J:cards/blue/ThunderStrike.java:39,58;
/// `instanceof Plasma` for an achievement, J:characters/AbstractPlayer.java:2612-2620), so the
/// state is one count per orb class, indexed by [`OrbId::index`]. Both writers dump the counts
/// (canonical_state.md §10). All zero is the empty list, and the zeroed value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OrbCounts(pub [i32; OrbId::COUNT]);

impl OrbCounts {
    /// `list.clear()`.
    pub fn clear(&mut self) {
        self.0 = [0; OrbId::COUNT];
    }

    /// `list.add(orb)`.
    pub fn add(&mut self, id: OrbId) {
        self.0[id.index()] = self.0[id.index()].wrapping_add(1);
    }

    /// The list's orbs of class `id`.
    pub const fn of(&self, id: OrbId) -> i32 {
        self.0[id.index()]
    }

    /// `list.isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&n| n == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list's value is its slots: `push`, `pop` and `clear` are `ArrayList`'s, an unused
    /// entry never shows, and no slots is the default.
    #[test]
    fn slots_are_a_list() {
        let mut s = OrbSlots::new();
        assert!(s.is_empty() && s.as_slice().is_empty());
        assert_eq!(s, OrbSlots::default());
        assert_eq!(s.pop(), None);
        let lightning = Orb {
            id: OrbId::Lightning,
            evoke_amount: 8,
            passive_amount: 3,
            base_evoke_amount: 8,
            base_passive_amount: 3,
        };
        s.push(Orb::EMPTY);
        s.push(lightning);
        assert_eq!(s.len(), 2);
        assert_eq!(s.as_slice(), [Orb::EMPTY, lightning]);
        assert!(s.as_slice()[0].is_empty_slot() && !lightning.is_empty_slot());
        assert_eq!(format!("{s:?}"), format!("{:?}", [Orb::EMPTY, lightning]));
        s.as_mut_slice()[0].passive_amount = 2;
        assert_eq!(s.as_slice()[0].passive_amount, 2);
        assert_eq!(s.pop(), Some(lightning));
        // The popped entry is not part of the value.
        let mut one = OrbSlots::new();
        one.push(Orb {
            passive_amount: 2,
            ..Orb::EMPTY
        });
        assert_eq!(s, one);
        s.clear();
        assert_eq!(s, OrbSlots::new());
        for _ in 0..MAX_ORBS {
            s.push(Orb::EMPTY);
        }
        assert_eq!(s.len(), MAX_ORBS);
    }

    #[test]
    #[should_panic(expected = "an eleventh orb slot")]
    fn an_eleventh_slot_panics() {
        let mut s = OrbSlots::new();
        for _ in 0..=MAX_ORBS {
            s.push(Orb::EMPTY);
        }
    }

    /// A Lightning's amounts with `evoke` and `passive` overwritten, as `new Lightning()` sets
    /// the base amounts (J:orbs/Lightning.java:39-42).
    fn lightning(evoke: i32, passive: i32) -> Orb {
        Orb {
            id: OrbId::Lightning,
            evoke_amount: evoke,
            passive_amount: passive,
            base_evoke_amount: 8,
            base_passive_amount: 3,
        }
    }

    /// Gives the player a Focus power of `amount` (the power object alone: its class is a stub
    /// of the stub pass and nothing here runs a hook of it).
    fn with_focus(amount: i32) -> Game {
        let mut g = Game::new(1);
        let mut focus = crate::powers::Power::base(PowerId::Focus, Creature::Player);
        focus.amount = amount;
        let p = g.powers.alloc(focus);
        g.player.c.powers.push(p);
        g
    }

    /// `applyFocus()`, the base body (:77-87): without Focus the base amounts; with it the base
    /// amounts plus Focus's, each floored at 0; a Plasma keeps its base amounts.
    #[test]
    fn apply_focus_is_the_base_body() {
        let amounts = |g: &Game, mut orb: Orb| {
            apply_focus_base(g, &mut orb);
            (orb.evoke_amount, orb.passive_amount)
        };
        assert_eq!(amounts(&Game::new(1), lightning(0, 0)), (8, 3));
        assert_eq!(amounts(&with_focus(2), lightning(8, 3)), (10, 5));
        assert_eq!(amounts(&with_focus(-5), lightning(8, 3)), (3, 0));
        assert_eq!(amounts(&with_focus(-9), lightning(8, 3)), (0, 0));
        // Java's int addition wraps before `Math.max`.
        assert_eq!(amounts(&with_focus(i32::MAX), lightning(8, 3)), (0, 0));
        let plasma = Orb {
            id: OrbId::Plasma,
            evoke_amount: 0,
            passive_amount: 0,
            base_evoke_amount: 2,
            base_passive_amount: 1,
        };
        assert_eq!(amounts(&with_focus(4), plasma), (2, 1));
    }

    /// `EmptyOrbSlot` is core: listed for the dump, implemented and built by id without a line
    /// of the list, and every class of the list is listed and is not it. An id whose class is
    /// not in the list is not built.
    #[test]
    fn the_empty_slot_is_the_base() {
        let g = Game::new(1);
        assert!(is_listed(OrbId::Empty) && is_implemented(OrbId::Empty));
        assert_eq!(new(&g, OrbId::Empty), Orb::EMPTY);
        assert_eq!(make_copy(&g, &Orb::EMPTY), Orb::EMPTY);
        assert!(CLASSES.iter().all(|c| c.id != OrbId::Empty));
        for c in CLASSES {
            assert!(is_listed(c.id));
            assert_eq!(is_implemented(c.id), c.ported);
            assert!(c.fields.is_empty(), "{:?} declares a field", c.id);
        }
        for id in OrbId::ALL {
            if id == OrbId::Empty || CLASSES.iter().any(|c| c.id == id) {
                continue;
            }
            assert!(!is_listed(id) && !is_implemented(id));
            let g = std::panic::AssertUnwindSafe(&g);
            assert!(std::panic::catch_unwind(|| new(&g, id)).is_err(), "{id:?}");
        }
    }

    /// The dispatchers reach an orb through its slot, or take a value that is in no slot. An
    /// empty slot's hooks are `EmptyOrbSlot`'s: nothing changes, with or without Focus (its
    /// `updateDescription` is text and nothing calls `applyFocus` on it). The base `applyFocus`
    /// is what a slotted orb gets whose class does not override it.
    #[test]
    fn the_dispatchers_address_a_slot() {
        let mut g = with_focus(2);
        g.player.orbs.push(Orb::EMPTY);
        g.player.orbs.push(Orb::EMPTY);
        let before = (
            g.player.orbs,
            g.am.actions.len(),
            g.am.pre_turn_actions.len(),
        );
        for slot in 0..2 {
            update_description(&mut g, slot);
            on_evoke(&mut g, slot);
            on_start_of_turn(&mut g, slot);
            on_end_of_turn(&mut g, slot);
            trigger_evoke_animation(&mut g, slot);
        }
        let mut free = Orb::EMPTY;
        update_description_of(&g, &mut free);
        assert_eq!(free, Orb::EMPTY);
        assert_eq!(
            (
                g.player.orbs,
                g.am.actions.len(),
                g.am.pre_turn_actions.len()
            ),
            before
        );
        // `applyFocus` on a slot writes that slot and no other.
        g.player.orbs.as_mut_slice()[1] = Orb {
            base_evoke_amount: 4,
            base_passive_amount: 1,
            ..Orb::EMPTY
        };
        apply_focus(&mut g, 1);
        assert_eq!(g.player.orbs.as_slice()[0], Orb::EMPTY);
        let o = g.player.orbs.as_slice()[1];
        assert_eq!((o.evoke_amount, o.passive_amount), (6, 3));
        let mut copy = o;
        copy.evoke_amount = 0;
        apply_focus_of(&g, &mut copy);
        assert_eq!(copy, o);
    }

    /// The history is a count per class: an empty list is all zero.
    #[test]
    fn counts_are_per_class() {
        let mut c = OrbCounts::default();
        assert!(c.is_empty());
        c.add(OrbId::Frost);
        c.add(OrbId::Frost);
        c.add(OrbId::Lightning);
        assert_eq!(
            (
                c.of(OrbId::Frost),
                c.of(OrbId::Lightning),
                c.of(OrbId::Dark)
            ),
            (2, 1, 0)
        );
        assert!(!c.is_empty());
        c.clear();
        assert_eq!(c, OrbCounts::default());
    }
}
