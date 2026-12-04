//! Java: com/megacrit/cardcrawl/relics/EmotionChip.java

use crate::actions::Action;
use crate::actions::defect::impulse_action::ImpulseAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `EmotionChip`.
pub struct EmotionChip;

/// The generated id the class registers under (`RelicId::EmotionChip`).
pub const ID: RelicId = RelicId::EmotionChip;

// `new EmotionChip()` (:10-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for EmotionChip {
    /// Ported in full (the multi-character port's S10 orb unit), with ImpulseAction. The class's
    /// state is the base class's `pulse` (`Relic::pulse`): "HP was lost since the last turn
    /// start", which the canonical relic record writes for this class (canonical_state.md §9.3).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStart()` (:21-27).
    fn at_turn_start(g: &mut Game, i: usize) {
        if g.player.relics[i].pulse {
            g.player.relics[i].pulse = false;
            // flash: display
            add_to_bottom(g, Action::Impulse(ImpulseAction::new()));
        }
    }

    /// `wasHPLost(damageAmount)` (:30-38).
    fn was_hp_lost(g: &mut Game, i: usize, damage_amount: i32) {
        if g.room.phase == RoomPhase::Combat && damage_amount > 0 {
            // flash: display
            if !g.player.relics[i].pulse {
                // beginPulse(): the flash timer (J:relics/AbstractRelic.java), display
                g.player.relics[i].pulse = true;
            }
        }
    }

    /// `onVictory()` (:41-43).
    fn on_victory(g: &mut Game, i: usize) {
        g.player.relics[i].pulse = false;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:46-48): the constructor (`new`)
}
