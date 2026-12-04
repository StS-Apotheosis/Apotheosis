//! Java: com/megacrit/cardcrawl/vfx/PlayerTurnEffect.java   [FX(ctor)]
//!
//! All its logic is in the constructor (:45-56); its completion calls `p.atEnergyGain()` for
//! every power (:91), which no power overrides, so the effect is never stored (DESIGN §4.7).

use crate::characters::abstract_player;
use crate::game::Game;
use crate::monsters::monster_group;
use crate::powers;
use crate::relics;

/// `new PlayerTurnEffect()`: `energy.recharge()`, the relics' then the powers'
/// `onEnergyRecharge`, `showIntent()`.
pub fn ctor(g: &mut Game) {
    abstract_player::energy_recharge(g);
    let mut i = 0;
    while i < g.player.relics.len() {
        relics::on_energy_recharge(g, i);
        i += 1;
    }
    let mut i = 0;
    while i < g.player.c.powers.len() {
        let p = g.player.c.powers[i];
        powers::on_energy_recharge(g, p);
        i += 1;
    }
    // sound: display
    monster_group::show_intent(g);
}
