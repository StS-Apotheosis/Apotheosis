//! Java: com/megacrit/cardcrawl/relics/AncientTeaSet.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};

/// `AncientTeaSet`.
pub struct AncientTeaSet;

/// The generated id the class registers under (`RelicId::AncientTeaSet`).
pub const ID: RelicId = RelicId::AncientTeaSet;

crate::java_fields! {
    /// J:relics/AncientTeaSet.java:13
    pub struct Fields {
        first_turn: bool = "firstTurn",
    }
}

// `new AncientTeaSet()` (:15-17): `Relic::make_copy` builds the object from the jar dump; its
// field initialiser is `new_data` below. Every `pulse` write is the glow.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:24-26)

impl RelicClass for AncientTeaSet {
    /// Ported in full, its out-of-combat hooks too (track E).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialiser: `firstTurn = true` (:13).
    fn new_data() -> RelicData {
        RelicData::AncientTeaSet(Fields { first_turn: true })
    }

    /// `atTurnStart()` (:37-49): on the battle-start pass (J:rooms/AbstractRoom.java:272), a
    /// counter at -2 (charged at a rest site) gives two energy, then a placeholder above it,
    /// both at the top.
    fn at_turn_start(g: &mut Game, i: usize) {
        if Self::f(g, i).first_turn {
            if g.player.relics[i].counter == -2 {
                // pulse = false: the glow
                g.player.relics[i].counter = -1;
                // flash: cosmetic
                add_to_top(g, Action::GainEnergy(GainEnergyAction::new(2)));
                add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            }
            Self::f_mut(g, i).first_turn = false;
        }
    }

    /// `atPreBattle()` (:52-54).
    fn at_pre_battle(g: &mut Game, i: usize) {
        Self::f_mut(g, i).first_turn = true;
    }

    /// `setCounter(counter)` (:57-62): the base `this.counter = counter`; `pulse = true` at -2
    /// is the glow (Slaver's Collar's is the one logic reader of `pulse`).
    fn set_counter(g: &mut Game, i: usize, counter: i32) {
        g.player.relics[i].counter = counter;
        // counter == -2 → pulse = true: the glow
    }

    /// `onEnterRestRoom()` (:65-69): charged (`counter = -2`); the flash and `pulse` are display.
    fn on_enter_rest_room(g: &mut Game, i: usize) {
        // flash(): display
        g.player.relics[i].counter = -2;
        // pulse = true: the glow
    }

    /// `canSpawn()` (:72-74): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   updateDescription (:29-34): text
    //   makeCopy (:77-79): the constructor (`new`)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:relics/AncientTeaSet.java:37-54): a counter of -2 (charged at a rest site,
    //! which a spec sets directly) gives two energy at the battle-start `atTurnStart` only, and
    //! is spent; any other counter gives nothing. Edge specs reach -2 rarely.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, RelicEntry, start_combat};
    use crate::trace::TraceOpts;

    fn game(counter: i32, energy: i32) -> Game {
        let mut s = CombatSpec::ironclad_starter(5, EncounterId::Cultist);
        s.energy_master = energy;
        s.relics.push(RelicEntry {
            id: ID,
            counter: Some(counter),
            used_up: None,
            grayscale: None,
            card: None,
        });
        let mut g = start_combat(&s, TraceOpts::NONE).unwrap();
        crate::settle::run_until_decision(&mut g);
        g
    }

    #[test]
    fn a_charged_set_gives_two_energy_on_the_first_turn_only() {
        let g = game(-2, 3);
        assert_eq!(g.player.relics[1].counter, -1);
        assert_eq!(g.player.energy, 5);
        assert!(!AncientTeaSet::f(&g, 1).first_turn);
        let mut g = game(-1, 3);
        assert_eq!(g.player.energy, 3);
        // A later turn start does nothing, whatever the counter.
        g.player.relics[1].counter = -2;
        g.am.actions.clear();
        <AncientTeaSet as RelicClass>::at_turn_start(&mut g, 1);
        assert!(g.am.actions.is_empty());
        assert_eq!(g.player.relics[1].counter, -2);
        // atPreBattle re-arms it.
        <AncientTeaSet as RelicClass>::at_pre_battle(&mut g, 1);
        <AncientTeaSet as RelicClass>::at_turn_start(&mut g, 1);
        assert_eq!(g.am.actions.len(), 2);
        assert!(g.am.actions[0].is_cosmetic());
        assert!(matches!(g.am.actions[1], Action::GainEnergy(_)));
    }
}
