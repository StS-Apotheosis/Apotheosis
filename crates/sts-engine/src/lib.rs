//! Java: (none; the crate root) — Slay the Spire game logic (Ironclad, Ascension 0): a faithful port of the decompiled Java.
//! See `docs/DESIGN.md`. No I/O and no RL notions live in this crate.
//!
//! Layout: the modules mirror `com/megacrit/cardcrawl/` (`actions/`, `cards/`, `characters/`,
//! `dungeons/`, `helpers/`, `monsters/`, `orbs/`, `potions/`, `powers/`, `relics/`, `rooms/`, `screens/`,
//! `shop/`, `stances/`, `ui/`, `vfx/`, and `creature` for `core/AbstractCreature`); each file names the Java file it
//! ports in its `//! Java:` header. The time-free execution model's own pieces (DESIGN §4) are `settle`
//! (busy, release points, D ∧ Q, the decision boundary) and the pass in
//! `dungeons::abstract_dungeon`. `spec` (CombatSpec/SetupOp), `input` (the combat ActionDesc
//! language), `canonical` (the dump, hash and `canonical_fields.json`), `trace` and `draw`
//! (feature `trace`) and `episode` implement docs/contracts/ for the lockstep driver.
//! `coverage` (feature `coverage`) counts what a lockstep campaign reached, `know` tracks the
//! public draw-pile knowledge for the RL env (not Java state), and `presets` names
//! the content lists of the M1 plan (`docs/research/2026-09-27-m1-plan.md`); `content` and
//! `export_line` are the O9 content mask and the shared episode export format; `free_kill` is
//! the free-kill detector (its hidden-read guard rides in `draw` and the draw-pile choke points);
//! `deck_effect` (with `relics::deck_effect`) says from the public state what an action does to
//! the master deck, the relics and the max HP (the RL env's `act_deck` table; not Java state).
//! `world` is the world-dependence signature a search over determinized copies reads (marks at
//! the reads of what `determinize` resamples, and a digest of it; not Java state).
//! `move_dist` is the distribution of a monster's move as the player can know it (the scripts'
//! own code enumerated under a probe; the beliefs under Runic Dome; not Java state).

#![forbid(unsafe_code)]

/// The static tables generated from the jar (`cargo xtask gen-data`, docs/DESIGN.md §3.3): the
/// crate `sts-generated` (`crates/sts-generated/src/`, with `ids.lock`), re-exported here so that
/// `crate::generated::…` and `sts_engine::generated::…` name them. A crate of its own so that an
/// edit to engine logic does not re-parse and re-check its ~16k lines.
pub use sts_generated as generated;
pub mod num;
pub mod rng;

pub mod draw;
pub mod trace;

pub mod actions;
pub mod canonical;
pub mod cards;
pub mod characters;
pub mod content;
pub mod coverage;
pub mod creature;
pub mod damage_arrays;
pub mod deck_effect;
pub mod determinize;
pub mod dungeons;
pub mod episode;
pub mod events;
pub mod export_line;
pub mod free_kill;
pub mod game;
pub mod helpers;
pub mod inline_vec;
pub mod input;
pub mod know;
pub mod map;
pub mod monsters;
pub mod move_dist;
pub mod next_rooms;
pub mod orbs;
pub mod potions;
pub mod powers;
pub mod presets;
pub mod relics;
pub mod rewards;
pub mod rooms;
pub mod screens;
pub mod settle;
pub mod shop;
pub mod spec;
pub mod stances;
pub mod ui;
pub mod vfx;
pub mod world;

pub use actions::TICK;
pub use episode::{Episode, EpisodeError, StepResult};
pub use game::{Game, Outcome, Stop};
pub use input::Input;
pub use spec::CombatSpec;

/// A code path reached content or a Java branch the engine does not port yet: the episode
/// stops with [`game::EngineError::Unimplemented`] (never a silent substitution, DESIGN §4.12).
pub fn content_missing(g: &mut game::Game, what: &'static str) {
    if g.error.is_none() {
        g.error = Some(game::EngineError::Unimplemented(what));
    }
}

/// `clone_fields!(Type { a, b, #[cfg(..)] c })`: `Clone` for a struct, field by field, whose
/// `clone_from` calls each field's own `clone_from`, so a `Vec` or `VecDeque` keeps its buffer
/// and a nested struct of this kind does the same. `#[derive(Clone)]` gives
/// `*self = source.clone()`, which frees every heap buffer of `self` and allocates new ones of
/// exactly the source's length. The search pool copies a game into a reused slot per leaf
/// (`sts_env`'s `EnvSlot::copy_episode_from`): field-wise, the copy allocates nothing once the
/// slot's buffers have grown, and the step after it finds its scratch and append-only lists with
/// their capacity (`env/pool-speed`'s `runs/pool-log.md`). `clone()` is the derived one. The
/// pattern names every field without `..`: a field added to the struct and not to the list fails
/// to compile.
#[macro_export]
macro_rules! clone_fields {
    ($t:ident { $( $(#[$m:meta])* $f:ident ),* $(,)? }) => {
        impl ::core::clone::Clone for $t {
            #[inline]
            fn clone(&self) -> Self {
                $t { $( $(#[$m])* $f: ::core::clone::Clone::clone(&self.$f), )* }
            }
            #[inline]
            fn clone_from(&mut self, source: &Self) {
                let $t { $( $(#[$m])* $f, )* } = source;
                $( $(#[$m])* ::core::clone::Clone::clone_from(&mut self.$f, $f); )*
            }
        }
    };
}

/// `unwired!(Class: FamilyClass, "javaMethod", "lines")`: a stub the scaffold wrote overrides a
/// Java method the family's trait has no hook for yet. It asserts at compile time that the class
/// is not `PORTED`, so the port cannot claim completeness while the override is unreachable.
/// The porter either wires the hook (a trait method, its dispatcher and its call site: core
/// work) or, for a hook outside the milestone's scope (relic pools, acquisition, events),
/// replaces the line with a comment naming the method; `tools/scaffold/scaffold.py --overrides
/// javaMethod` lists such classes again when the hook lands.
#[macro_export]
macro_rules! unwired {
    ($t:ident : $tr:ident, $method:literal, $lines:literal) => {
        const _: () = assert!(
            !<$t as $tr>::PORTED,
            concat!(
                stringify!($t),
                " overrides `",
                $method,
                "` (:",
                $lines,
                "), which has no hook in `",
                stringify!($tr),
                "` yet: wire it or record why it is out of scope before flipping PORTED"
            )
        );
    };
}

/// `cme_guard!(len_before, len_after, cursor)`: debug builds panic where Java's enhanced-for
/// over an `ArrayList` would throw `ConcurrentModificationException` (M1 plan Decision 20).
///
/// Java's `ArrayList.Itr` ends the loop when `hasNext()` finds `cursor == size`, and `next()`
/// throws if the list was structurally modified since the iterator was made. So after a body
/// that changed the list, the loop ends quietly only when the cursor sits exactly at the new
/// size; otherwise the next `next()` throws. The guard is
/// `debug_assert!(len_after == len_before || cursor == len_after)`, placed at the end of the
/// ported loop body, where `len_before` is the list's length when the body started, `len_after`
/// its length now and `cursor` the index of the next element (the body's index + 1).
///
/// Only on loops that are enhanced-for loops over an `ArrayList` in Java; ported indexed Java
/// loops (`for (int i = 0; i < list.size(); i++)`) stay unguarded, since Java never throws there.
/// **Limitation:** the length stands in for `modCount`, so an add plus a remove in one body
/// (length unchanged), which Java detects, goes undetected. The guarded sites are listed in
/// `notes/design.md`.
#[macro_export]
macro_rules! cme_guard {
    ($len_before:expr, $len_after:expr, $cursor:expr) => {{
        let (len_before, len_after, cursor): (usize, usize, usize) =
            ($len_before, $len_after, $cursor);
        debug_assert!(
            len_after == len_before || cursor == len_after,
            "Java CME at {}:{}: the list went from {} to {} elements with the cursor at {}",
            file!(),
            line!(),
            len_before,
            len_after,
            cursor
        );
    }};
}

#[cfg(test)]
mod cme_guard_tests {
    //! Java-cited (`java/util/ArrayList.java`, `Itr`: `hasNext()` is `cursor != size`, `next()`
    //! calls `checkForComodification()` first): an enhanced-for over a 3-element list.

    #[test]
    fn an_unchanged_list_or_a_cursor_at_the_new_size_passes() {
        cme_guard!(3, 3, 1);
        cme_guard!(3, 3, 3);
        // Removed an element while at index 1: cursor 2 == size 2, hasNext() is false.
        cme_guard!(3, 2, 2);
        // Removed two while at index 0: cursor 1 == size 1, the loop ends. (An add can never end
        // the loop quietly: the cursor is at most the old size.)
        cme_guard!(3, 1, 1);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Java CME at")]
    fn an_add_mid_loop_throws() {
        cme_guard!(3, 4, 2);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Java CME at")]
    fn an_add_at_the_last_element_throws() {
        // hasNext(): cursor 3 != size 4, so next() runs and throws.
        cme_guard!(3, 4, 3);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Java CME at")]
    fn a_remove_at_the_last_element_throws() {
        // hasNext(): cursor 3 != size 2 (`!=`, not `<`), so next() runs and throws.
        cme_guard!(3, 2, 3);
    }
}
