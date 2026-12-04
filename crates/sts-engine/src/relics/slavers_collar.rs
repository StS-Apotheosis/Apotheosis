//! Java: com/megacrit/cardcrawl/relics/SlaversCollar.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::enums::EnemyType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `SlaversCollar`.
pub struct SlaversCollar;

/// The generated id the class registers under (`RelicId::SlaversCollar`).
pub const ID: RelicId = RelicId::SlaversCollar;

// `new SlaversCollar()` (:11-13): `Relic::make_copy` builds the object from the jar dump; it has
// no field initialisers.

impl RelicClass for SlaversCollar {
    /// It creates nothing.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `beforeEnergyPrep()` (:32-46), from `preBattlePrep` before `energy.prep()`: in a room with
    /// `eliteTrigger`, or with a BOSS-type monster in the group, `beginLongPulse()` (`pulse =
    /// true`; its `flashTimer` is display) and one more `energyMaster` (Java int `++`, which
    /// wraps at `i32::MAX`: edge loadouts reach it). `flash()` is display.
    fn before_energy_prep(g: &mut Game, i: usize) {
        let mut is_elite_or_boss = g.room.elite_trigger;
        for m in &g.mons.list {
            if m.ty == EnemyType::Boss {
                is_elite_or_boss = true;
            }
        }
        if is_elite_or_boss {
            g.player.relics[i].pulse = true;
            g.player.energy_master = g.player.energy_master.wrapping_add(1);
        }
    }

    /// `onVictory()` (:49-54): after an elite or boss fight, the extra energy goes again
    /// (`energyMaster--`, wrapping) and `stopPulse()`.
    fn on_victory(g: &mut Game, i: usize) {
        if g.player.relics[i].pulse {
            g.player.energy_master = g.player.energy_master.wrapping_sub(1);
            g.player.relics[i].pulse = false;
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   updateDescription (:25-30): text
    //   makeCopy (:57-59): the constructor (`new`)
}

// Private helpers with no logic: setDescription(c) (:20-22): text.

#[cfg(test)]
mod tests {
    //! Java-cited (J:relics/SlaversCollar.java:32-54, characters/AbstractPlayer.java:1821-1825):
    //! the BOSS-type branch, which no ported monster reaches yet, the first copy only, and the
    //! int wrap at `i32::MAX`.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::relics;
    use crate::spec::{CombatSpec, RelicEntry, SpecRoom, start_combat};
    use crate::trace::TraceOpts;

    fn collar_spec(room: SpecRoom, copies: usize, energy: i32) -> CombatSpec {
        let mut s = CombatSpec::ironclad_starter(5, EncounterId::JawWorm);
        s.room = room;
        s.energy_master = energy;
        s.relics = vec![
            RelicEntry {
                id: ID,
                counter: None,
                used_up: None,
                grayscale: None,
                card: None,
            };
            copies
        ];
        s
    }

    #[test]
    fn elite_rooms_and_boss_type_monsters_add_one_energy_until_victory() {
        // A monster room: nothing.
        let g = start_combat(&collar_spec(SpecRoom::Monster, 1, 3), TraceOpts::NONE).unwrap();
        assert_eq!(g.player.energy_master, 3);
        assert!(!g.player.relics[0].pulse);
        // A boss room is not `eliteTrigger`: nothing without a BOSS-type monster.
        let g = start_combat(&collar_spec(SpecRoom::Boss, 1, 3), TraceOpts::NONE).unwrap();
        assert_eq!(g.player.energy_master, 3);
        // An elite room: +1 on the first copy only (`getRelic`), and back on victory.
        let mut g = start_combat(&collar_spec(SpecRoom::Elite, 2, 3), TraceOpts::NONE).unwrap();
        assert_eq!(g.player.energy_master, 4);
        assert!(g.player.relics[0].pulse && !g.player.relics[1].pulse);
        relics::on_victory(&mut g, 1);
        assert_eq!(g.player.energy_master, 4);
        relics::on_victory(&mut g, 0);
        assert_eq!(g.player.energy_master, 3);
        assert!(!g.player.relics[0].pulse);
        relics::on_victory(&mut g, 0);
        assert_eq!(g.player.energy_master, 3);
        // A BOSS-type monster in a monster room counts too.
        let mut g = start_combat(&collar_spec(SpecRoom::Monster, 1, 3), TraceOpts::NONE).unwrap();
        g.mons.list[0].ty = EnemyType::Boss;
        relics::before_energy_prep(&mut g, 0);
        assert_eq!(g.player.energy_master, 4);
        // Java's int ++ and -- wrap.
        let mut g =
            start_combat(&collar_spec(SpecRoom::Elite, 1, i32::MAX), TraceOpts::NONE).unwrap();
        assert_eq!(g.player.energy_master, i32::MIN);
        relics::on_victory(&mut g, 0);
        assert_eq!(g.player.energy_master, i32::MAX);
    }
}
