//! Java: none. The state reader (`crate::canonical::load`): an event's page that a card picker or a
//! reward screen covers, put back on a game just loaded without replaying the button that opened
//! the screen (which would charge the gold, roll the rewards or apply the effect a second time).
//! Which page, and what its button opened, each class says ([`super::EventClass::page_under`]);
//! here the screen up is checked against it. Written by colonbiya1214 (the public repository's
//! pull request #14).

use super::ev_mut;
use crate::game::Game;
use crate::generated::enums::CurrentScreen;

/// What the button before the page opened over it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Picker {
    /// A one-card upgrade grid.
    Upgrade,
    /// A one-card transform grid.
    Transform,
    /// A one-card removal grid.
    Purge,
    /// A one-card grid of no such purpose.
    Single,
    /// A two-card grid of no such purpose.
    Pair,
    /// A reward screen.
    Reward,
    /// Nothing, or what it opened has closed.
    Closed,
}

/// The page with its one button (`label`), once the screen up is the one `picker` names (its
/// count and its purpose; the page may also stand uncovered, its screen closed): a grid of
/// another kind is refused.
pub(super) fn restore(g: &mut Game, label: i32, picker: Picker) -> Result<(), &'static str> {
    match g.ui.screen {
        CurrentScreen::Grid => {
            let grid = &g.ui.grid;
            if matches!(picker, Picker::Closed | Picker::Reward)
                || grid.deck_target.is_none()
                || grid.is_just_for_confirming
                || grid.num_cards != if picker == Picker::Pair { 2 } else { 1 }
                || grid.for_upgrade != (picker == Picker::Upgrade)
                || grid.for_purge != (picker == Picker::Purge)
                || grid.for_transform != (picker == Picker::Transform)
            {
                return Err("event and deck picker disagree");
            }
        }
        CurrentScreen::CombatReward | CurrentScreen::CardReward if picker == Picker::Reward => {}
        CurrentScreen::None => {}
        _ => return Err("unexpected screen above event dialog"),
    }
    ev_mut(g).dialog.add_option(label, &[], false);
    Ok(())
}
