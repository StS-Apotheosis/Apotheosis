//! Java: com/megacrit/cardcrawl/stances/AbstractStance.java, stances/NeutralStance.java — the
//! stance class trait ([`StanceClass`]: one method per `AbstractStance` hook, whose default is
//! the base body) and one dispatcher per hook, with `getStanceFromName` ([`new`]).
//!
//! **Adding a class** is its file (`impl StanceClass for …`), its `pub mod` line and its line in
//! [`stance_classes!`]'s list below; the list derives everything else ([`new`], [`is_listed`],
//! [`is_implemented`], every dispatcher's arm, the class's entry in `canonical_fields.json`).
//! `NeutralStance` is the family's [`Base`], in core, and has no line. Core code never names a
//! stance class: it compares [`StanceId`]s and builds by id.
//!
//! A stance object is its class: no stance class has an instance field
//! (J:stances/AbstractStance.java:17-26 is text, colour, image and particle timers; the three
//! classes add a static sound handle). So a stance is a [`StanceId`] wherever an action holds
//! one, and `player.stance` is the same id in one byte
//! ([`PlayerStance`](crate::characters::abstract_player::PlayerStance)); a hook takes no
//! receiver.
//!
//! **The call sites** (the multi-character port's step S10). `ChangeStanceAction` is the one
//! place a stance is entered and left (`actions/watcher/change_stance_action.rs`); the damage
//! pipeline calls [`at_damage_give`] and [`at_damage_receive`] between the powers' give and
//! receive hooks and their `Final` ones (`cards/abstract_card.rs`: `applyPowers` and
//! `calculateCardDamage`, single and multi; `cards/damage_info.rs`: `DamageInfo.applyPowers`,
//! both owners; `monsters/abstract_monster.rs`: the intent damage); the turn calls
//! [`on_play_card`], [`on_end_of_turn`] (`actions/game_action_manager.rs`) and
//! [`at_start_of_turn`] (`characters/abstract_player.rs`).
//!
//! **For `NeutralStance` every hook is the base body**: the damage hooks return the damage's own
//! bits (a match on the stance's id and a move of the value: no float operation), the others
//! do nothing. An Ironclad never leaves Neutral, so its float order is what it was before the
//! sites existed (`tests::neutral_is_the_base`, the determinism set).
//!
//! **An unported stance is never entered**: `ChangeStanceAction` stops the episode at
//! [`content_gate`] before it builds one, so the dispatchers below never reach a stub's body.

pub mod calm_stance;
pub mod divinity_stance;
pub mod wrath_stance;

use crate::canonical::fields::ClassInfo;
use crate::cards::CardRef;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::StanceId;

/// Implemented by [`stance_classes!`] for the classes of its list, so a class file without its
/// line there does not compile.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not in the list of `stance_classes!`",
    label = "add `StanceId::… => module::{Self}` to the list in stances/mod.rs",
    note = "registering a class is its `pub mod` line and its line in the family's list"
)]
pub trait Registered {}

/// One stance class: `AbstractStance`'s hooks. Each default is the base body
/// (J:stances/AbstractStance.java); a class overrides what its Java class overrides. Private
/// helpers are free functions of the class's module.
pub trait StanceClass: Registered {
    /// Content registration: whether the class and everything it creates (actions) is ported.
    const PORTED: bool;

    /// `onEnterStance()` (:36-37).
    fn on_enter_stance(_g: &mut Game) {}

    /// `onExitStance()` (:39-40).
    fn on_exit_stance(_g: &mut Game) {}

    /// `atStartOfTurn()` (:30-31).
    fn at_start_of_turn(_g: &mut Game) {}

    /// `onEndOfTurn()` (:33-34).
    fn on_end_of_turn(_g: &mut Game) {}

    /// `atDamageGive(damage, type)` (:42-44).
    fn at_damage_give(damage: f32, _ty: DamageType) -> f32 {
        damage
    }

    /// `atDamageReceive(damage, damageType)` (:50-52).
    fn at_damage_receive(damage: f32, _ty: DamageType) -> f32 {
        damage
    }

    /// `onPlayCard(card)` (:54-55).
    fn on_play_card(_g: &mut Game, _card: CardRef) {}
}

/// `NeutralStance`, the family's base class in core (its `onEnterStance` is empty,
/// J:stances/NeutralStance.java:24-25), and the base bodies for a stance whose class is not in
/// the list.
pub struct Base;

impl Registered for Base {}

impl StanceClass for Base {
    const PORTED: bool = false;
}

/// The list of stance classes. From each line `StanceId::X => module::Class` it derives: a
/// compile-time check that `module::ID` is `StanceId::X`; [`Registered`] for the class; the
/// class's row in [`CLASSES`] (its entry in `canonical_fields.json`; stance classes have no
/// private fields) and its arms in [`new`], [`is_listed`], [`is_implemented`] and, through
/// `stance_dispatch!`, in every dispatcher below.
macro_rules! stance_classes {
    ($( StanceId::$id:ident => $m:ident :: $t:ident ),* $(,)?) => {
        stance_classes! { @emit ($) $( $id [$m::$t] ($m) )* }
    };
    (@emit ($d:tt) $( $id:ident [$t:ty] ($($seg:ident)::+) )*) => {
        $( const _: () = assert!(
            matches!($($seg)::+::ID, StanceId::$id),
            concat!("the class list pairs ", stringify!($id), " with a module whose ID differs")
        ); )*
        $( impl Registered for $t {} )*

        /// Every class of the list, in list order.
        pub const CLASSES: &[ClassInfo<StanceId>] = &[
            $( ClassInfo {
                id: StanceId::$id,
                ported: <$t as StanceClass>::PORTED,
                fields: &[],
            }, )*
        ];

        /// Whether `canonical_fields` covers a stance's class, so that its record's `f` is `{}`
        /// and not `null` (canonical_state.md §9.5, §13): a class of the list, ported or not
        /// ([`CLASSES`]), and `NeutralStance`, the family's base class in core, which both
        /// writers give `{}` without a class entry.
        pub fn is_listed(id: StanceId) -> bool {
            match id {
                StanceId::Neutral => true,
                $( StanceId::$id => true, )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// Whether the engine implements a stance class: its [`StanceClass::PORTED`]; a
        /// `NeutralStance` is core.
        pub fn is_implemented(id: StanceId) -> bool {
            match id {
                StanceId::Neutral => true,
                $( StanceId::$id => <$t as StanceClass>::PORTED, )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// `AbstractStance.getStanceFromName(name)` (:93-112): a new stance object of the
        /// class named `id` (`new CalmStance()`, …, `new NeutralStance()`), which is its id (the
        /// module docs). Panics for an id without a class in the list, where Java logs an
        /// error and returns null: nothing but a registered class is ever built.
        pub fn new(id: StanceId) -> StanceId {
            match id {
                StanceId::Neutral => id,
                $( StanceId::$id => id, )*
                #[allow(unreachable_patterns)]
                other => panic!("stances::new: {other:?} has no class in `stance_classes!`"),
            }
        }

        /// `stance_dispatch!(id => hook(args…))`: calls `hook` of the class of `id` (the base
        /// bodies, `NeutralStance`'s, for an id outside the list).
        macro_rules! stance_dispatch {
            ($d idv:expr => $d hook:ident ( $d ( $d a:expr ),* )) => {
                match $d idv {
                    $( StanceId::$id => <$t as StanceClass>::$d hook( $d ( $d a ),* ), )*
                    #[allow(unreachable_patterns)]
                    _ => <Base as StanceClass>::$d hook( $d ( $d a ),* ),
                }
            };
        }
    };
}

stance_classes! {
    StanceId::Calm => calm_stance::CalmStance,
    StanceId::Divinity => divinity_stance::DivinityStance,
    StanceId::Wrath => wrath_stance::WrathStance,
}

/// Not Java: the content gate of a stance about to be built by id (DESIGN §7.8's rule, as
/// `relics::content_gate` for a relic and `abstract_card::content_gate` for a card): whether
/// the class of `id` is ported; if not, the episode stops `Unimplemented` with the class named
/// (`stances.CalmStance`), and the caller builds nothing and runs no hook of the class (a
/// stub's bodies are `todo!`). `ChangeStanceAction` is the one caller: nothing else enters a
/// stance.
pub fn content_gate(g: &mut Game, id: StanceId) -> bool {
    if is_implemented(id) {
        true
    } else {
        crate::content_missing(g, id.java_class());
        false
    }
}

// ---------------------------------------------------------------------------------------------
// Hook dispatchers: each calls the hook of the class of `stance`, the object Java calls the
// method on (`player.stance.id()` for `AbstractDungeon.player.stance`).

/// `stance.onEnterStance()`.
pub fn on_enter_stance(g: &mut Game, stance: StanceId) {
    stance_dispatch!(stance => on_enter_stance(g))
}

/// `stance.onExitStance()`.
pub fn on_exit_stance(g: &mut Game, stance: StanceId) {
    stance_dispatch!(stance => on_exit_stance(g))
}

/// `stance.atStartOfTurn()`.
pub fn at_start_of_turn(g: &mut Game, stance: StanceId) {
    stance_dispatch!(stance => at_start_of_turn(g))
}

/// `stance.onEndOfTurn()`.
pub fn on_end_of_turn(g: &mut Game, stance: StanceId) {
    stance_dispatch!(stance => on_end_of_turn(g))
}

/// `stance.atDamageGive(damage, type, card)` → `atDamageGive(damage, type)` (:46-48), and the
/// two-argument form itself (`DamageInfo.applyPowers`, J:cards/DamageInfo.java:86).
#[inline]
pub fn at_damage_give(
    stance: StanceId,
    damage: f32,
    ty: DamageType,
    _card: Option<CardRef>,
) -> f32 {
    stance_dispatch!(stance => at_damage_give(damage, ty))
}

/// `stance.atDamageReceive(damage, damageType)`.
#[inline]
pub fn at_damage_receive(stance: StanceId, damage: f32, ty: DamageType) -> f32 {
    stance_dispatch!(stance => at_damage_receive(damage, ty))
}

/// `stance.onPlayCard(card)`.
pub fn on_play_card(g: &mut Game, stance: StanceId, card: CardRef) {
    stance_dispatch!(stance => on_play_card(g, card))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `NeutralStance` is core: listed for the dump, implemented and buildable without a line,
    /// and every class of the list is too. Its damage hooks are the base bodies, which return
    /// the damage's own bits (no float operation), whatever the type.
    #[test]
    fn neutral_is_the_base() {
        assert!(is_listed(StanceId::Neutral) && is_implemented(StanceId::Neutral));
        assert_eq!(new(StanceId::Neutral), StanceId::Neutral);
        assert!(CLASSES.iter().all(|c| c.id != StanceId::Neutral));
        for c in CLASSES {
            assert!(is_listed(c.id));
            assert_eq!(is_implemented(c.id), c.ported);
            assert_eq!(new(c.id), c.id);
        }
        for bits in [0u32, 0x8000_0000, 0x4123_4567, 0x7FC0_0000, 0x0000_0001] {
            let d = f32::from_bits(bits);
            for ty in [DamageType::Normal, DamageType::Thorns, DamageType::HpLoss] {
                let give = at_damage_give(StanceId::Neutral, d, ty, None);
                assert_eq!(give.to_bits(), bits);
                assert_eq!(at_damage_receive(StanceId::Neutral, d, ty).to_bits(), bits);
            }
        }
    }

    /// An id whose class is not in the list is no stance object: `new` refuses it, and the dump
    /// writes its `f` as `null` (the jar warns `unported:<class>`).
    #[test]
    fn an_unlisted_class_is_not_built() {
        for id in StanceId::ALL {
            if id == StanceId::Neutral || CLASSES.iter().any(|c| c.id == id) {
                continue;
            }
            assert!(!is_listed(id) && !is_implemented(id));
            assert!(std::panic::catch_unwind(|| new(id)).is_err(), "{id:?}");
        }
    }
}
