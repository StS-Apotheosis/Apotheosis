//! Java: com/megacrit/cardcrawl/relics/UnceasingTop.java
//!
//! Draws a card whenever the hand refreshes empty. `onRefreshHand` runs from
//! `hand.refreshHandLayout()`, which the action manager calls when its queue drains, and which
//! `closeCurrentScreen` calls through `showCombatPanels`: so it never fires while a select screen
//! is up (`!isScreenUp`), and it can fire when one closes (V3, DESIGN §4.10).
//! `GameActionManager` calls `disableUntilTurnEnds` for the end-of-turn autoplay item (through
//! the relic dispatcher, `relics::disable_until_turn_ends`).

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::{PowerId, RelicId};
use crate::relics::{RelicClass, RelicData};

/// `UnceasingTop`.
pub struct UnceasingTop;

/// The generated id the class registers under (`RelicId::UnceasingTop`).
pub const ID: RelicId = RelicId::UnceasingTop;

crate::java_fields! {
    /// J:relics/UnceasingTop.java:10-11
    pub struct Fields {
        can_draw: bool = "canDraw",
        disabled_until_end_of_turn: bool = "disabledUntilEndOfTurn",
    }
}

// `new UnceasingTop()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for UnceasingTop {
    /// Ported in full (M2, T3).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers: `canDraw = false`, `disabledUntilEndOfTurn = false` (:10-11).
    fn new_data() -> RelicData {
        RelicData::UnceasingTop(Fields {
            can_draw: false,
            disabled_until_end_of_turn: false,
        })
    }

    /// `atPreBattle()` (:23-25).
    fn at_pre_battle(g: &mut Game, i: usize) {
        Self::f_mut(g, i).can_draw = false;
    }

    /// `atTurnStart()` (:28-31).
    fn at_turn_start(g: &mut Game, i: usize) {
        let f = Self::f_mut(g, i);
        f.can_draw = true;
        f.disabled_until_end_of_turn = false;
    }

    /// `disableUntilTurnEnds()` (:33-35).
    fn disable_until_turn_ends(g: &mut Game, i: usize) {
        Self::f_mut(g, i).disabled_until_end_of_turn = true;
    }

    /// `onRefreshHand()` (:38-52).
    fn on_refresh_hand(g: &mut Game, i: usize) {
        let f = Self::f(g, i);
        if g.am.actions.is_empty()
            && g.player.hand.is_empty()
            && !g.am.turn_has_ended
            && f.can_draw
            && !has_power(g, Creature::Player, PowerId::NoDraw)
            && !g.ui.is_screen_up
            && g.room.phase == RoomPhase::Combat
            && !f.disabled_until_end_of_turn
            && (!g.player.discard.is_empty() || !g.player.draw.is_empty())
        {
            // flash(): display
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let a = DrawCardAction::new(g, Some(Creature::Player), 1, false);
            add_to_bottom(g, Action::DrawCard(a));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:55-57): the constructor (`new`)
}
