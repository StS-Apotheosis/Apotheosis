//! Java: com/megacrit/cardcrawl/powers/watcher/WaveOfTheHandPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, weak_power};

/// `WaveOfTheHandPower`.
pub struct WaveOfTheHandPower;

/// The generated id the class registers under (`PowerId::WaveOfTheHandPower`).
pub const ID: PowerId = PowerId::WaveOfTheHandPower;

/// `new WaveOfTheHandPower(owner, newAmount)` (:18-25).
pub fn new(owner: Creature, new_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = new_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for WaveOfTheHandPower {
    /// Everything it creates (ApplyPowerAction, WeakPower, RemoveSpecificPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onGainedBlock(blockAmount)` (:28-37).
    ///
    /// One Weak (`amount`, not a source monster) per monster of the room's list, dead or alive
    /// (the action skips a dead target). `isFast` changes nothing under FAST_MODE
    /// (`startingDuration` 0.1F either way); the attack effect is cosmetic.
    fn on_gained_block(g: &mut Game, p: PowerRef, block: f32) {
        if block > 0.0 {
            // :30 flash: cosmetic
            let amount = g.powers[p].amount;
            // :33 an enhanced-for over `monsters.monsters`.
            let mut i = 0;
            while i < g.mons.list.len() {
                let cme_len = g.mons.list.len();
                let mo = Creature::Monster(g.mons.list[i].r);
                let w = weak_power::new(mo, amount, false);
                let a = ApplyPowerAction::new(g, Some(mo), Some(Creature::Player), w, amount);
                add_to_bottom(g, Action::ApplyPower(a));
                i += 1;
                crate::cme_guard!(cme_len, g.mons.list.len(), i);
            }
        }
    }

    /// `atEndOfRound()` (:40-42).
    ///
    /// The removal names the owner as target and source, by id.
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        let owner = Some(g.powers[p].owner);
        let a = RemoveSpecificPowerAction::by_id(owner, owner, ID);
        add_to_bottom(g, Action::RemoveSpecificPower(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:45-47): text
}
