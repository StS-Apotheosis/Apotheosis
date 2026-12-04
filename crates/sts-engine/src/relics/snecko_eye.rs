//! Java: com/megacrit/cardcrawl/relics/SneckoEye.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::confusion_power;
use crate::relics::RelicClass;

/// `SneckoEye`.
pub struct SneckoEye;

/// The generated id the class registers under (`RelicId::SneckoEye`).
pub const ID: RelicId = RelicId::SneckoEye;

// `new SneckoEye()` (:11-13): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for SneckoEye {
    /// Everything it creates (ApplyPowerAction, ConfusionPower) is ported, and its acquisition
    /// hooks (track E).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atPreBattle()` (:31-34): `ApplyPowerAction(p, p, ConfusionPower(p))`, whose stack
    /// amount is the power's own `amount` (-1, J:actions/common/ApplyPowerAction.java:88-90),
    /// at the bottom.
    fn at_pre_battle(g: &mut Game, _i: usize) {
        // flash: cosmetic
        let p = Creature::Player;
        let pw = confusion_power::new(p);
        let amount = pw.amount;
        let a = ApplyPowerAction::new(g, Some(p), Some(p), pw, amount);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `onEquip()` (:21-23): `masterHandSize += 2`. A combat spec obtains its relics without
    /// `onEquip` (`instantObtain(p, slot, false)`, DESIGN §7.8 step 3, on both sides) and sets
    /// `master_hand_size` itself.
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.master_hand_size = g.player.master_hand_size.wrapping_add(2);
    }

    /// `onUnequip()` (:26-28): `masterHandSize -= 2`.
    fn on_unequip(g: &mut Game, _i: usize) {
        g.player.master_hand_size = g.player.master_hand_size.wrapping_sub(2);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:37-39): the constructor (`new`)
}
