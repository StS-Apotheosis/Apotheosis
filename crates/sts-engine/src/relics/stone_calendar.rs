//! Java: com/megacrit/cardcrawl/relics/StoneCalendar.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::create_damage_matrix;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `StoneCalendar`.
pub struct StoneCalendar;

/// The generated id the class registers under (`RelicId::StoneCalendar`).
pub const ID: RelicId = RelicId::StoneCalendar;

// `new StoneCalendar()` (:15-17): `Relic::make_copy` builds the object from the jar dump.
// `beginLongPulse()` and `stopPulse()` below only move `pulse`, the glow.

impl RelicClass for StoneCalendar {
    /// Everything it creates (RelicAboveCreatureAction, DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:25-27).
    fn at_battle_start(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    /// `atTurnStart()` (:30-35): also at battle start (J:rooms/AbstractRoom.java:272).
    /// `counter++` is a Java int increment.
    fn at_turn_start(g: &mut Game, i: usize) {
        let r = &mut g.player.relics[i];
        r.counter = r.counter.wrapping_add(1);
        // counter == 7: beginLongPulse(), the glow
    }

    /// `onPlayerEndTurn()` (:38-48): at the end of the seventh turn, 52 THORNS damage to every
    /// enemy (null source), at the bottom, and the relic turns grey.
    fn on_player_end_turn(g: &mut Game, i: usize) {
        if g.player.relics[i].counter == 7 {
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let damage = create_damage_matrix(g, 52, true);
            // AttackEffect.BLUNT_HEAVY: cosmetic
            let a = DamageAllEnemiesAction::new(None, Some(damage), DamageType::Thorns, false);
            add_to_bottom(g, Action::DamageAllEnemies(a));
            // stopPulse(): the glow
            g.player.relics[i].grayscale = true;
        }
    }

    /// `justEnteredRoom(room)` (:51-53).
    fn just_entered_room(g: &mut Game, i: usize) {
        g.player.relics[i].grayscale = false;
    }

    /// `onVictory()` (:56-59).
    fn on_victory(g: &mut Game, i: usize) {
        g.player.relics[i].counter = -1;
        // stopPulse(): the glow
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   makeCopy (:62-64): the constructor (`new`)
}
