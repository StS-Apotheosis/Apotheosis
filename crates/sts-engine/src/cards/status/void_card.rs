//! Java: com/megacrit/cardcrawl/cards/status/VoidCard.java — `use` and `upgrade` are empty
//! (:35-40); the constructor's values (cost -2, STATUS, NONE, ethereal) come from the jar dump
//! (`CardDef`). It exhausts at the end of the turn through the base `triggerOnEndOfPlayerTurn`.

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::lose_energy_action::LoseEnergyAction;
use crate::cards::abstract_card::CardClass;
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `VoidCard`.
pub struct VoidCard;

/// The generated id the class registers under (`CardId::Void`).
pub const ID: CardId = CardId::Void;

impl CardClass for VoidCard {
    /// Ported in full (M2 T1b): LoseEnergyAction and the ethereal path are ported.
    const PORTED: bool = true;

    /// `triggerWhenDrawn()` (:30-32).
    fn trigger_when_drawn(g: &mut Game, _c: CardRef) {
        add_to_bottom(g, Action::LoseEnergy(LoseEnergyAction::new(1)));
    }

    /// `use(p, m)` (:35-36): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `upgrade()` (:39-40): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
