//! Java: com/megacrit/cardcrawl/relics/Inserter.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::increase_max_orb_action::IncreaseMaxOrbAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Inserter`.
pub struct Inserter;

/// The generated id the class registers under (`RelicId::Inserter`).
pub const ID: RelicId = RelicId::Inserter;

// `new Inserter()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Inserter {
    /// Everything it creates (RelicAboveCreatureAction, IncreaseMaxOrbAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:21-23).
    fn on_equip(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    /// `atTurnStart()` (:26-39).
    fn at_turn_start(g: &mut Game, i: usize) {
        // Also at battle start (J:rooms/AbstractRoom.java:272). A counter still at -1 (never
        // equipped: a spec's default) jumps to 1. The increments are Java int arithmetic.
        let r = &mut g.player.relics[i];
        if r.counter == -1 {
            r.counter = r.counter.wrapping_add(2);
        } else {
            r.counter = r.counter.wrapping_add(1);
        }
        if r.counter == 2 {
            r.counter = 0;
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            add_to_bottom(g, Action::IncreaseMaxOrb(IncreaseMaxOrbAction::new(1)));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:42-44): the constructor (`new`)
}
