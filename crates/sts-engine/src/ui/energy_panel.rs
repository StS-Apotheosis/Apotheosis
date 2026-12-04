//! Java: com/megacrit/cardcrawl/ui/panels/EnergyPanel.java — the static `totalCount`
//! (`g.player.energy`) and its three writers (:53-83).
//!
//! `totalCount` is a Java `int`, and `+=`/`-=` on it wrap (JLS §15.18.2): `addEnergy` can receive
//! a spec-driven `energyMaster` up to `i32::MAX` (`EnergyManager.recharge` with Ice Cream,
//! `GainEnergyAndEnableControlsAction`), and the 999 cap only runs after the sum.

use crate::game::Game;

/// `setEnergy(energy)` (:53-58).
pub fn set_energy(g: &mut Game, energy: i32) {
    g.player.energy = energy;
    // RefreshEnergyEffect, energyVfxTimer, fontScale: display
}

/// `addEnergy(e)` (:60-73): `totalCount += e` (wrapping), then the cap at 999.
pub fn add_energy(g: &mut Game, e: i32) {
    g.player.energy = g.player.energy.wrapping_add(e);
    // ADRENALINE achievement: not modelled
    if g.player.energy > 999 {
        g.player.energy = 999;
    }
}

/// `useEnergy(e)` (:75-83): `totalCount -= e` (wrapping), then the floor at 0.
pub fn use_energy(g: &mut Game, e: i32) {
    g.player.energy = g.player.energy.wrapping_sub(e);
    if g.player.energy < 0 {
        g.player.energy = 0;
    }
}
