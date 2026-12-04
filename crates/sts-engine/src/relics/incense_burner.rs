//! Java: com/megacrit/cardcrawl/relics/IncenseBurner.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::intangible_player_power;
use crate::relics::RelicClass;

/// `IncenseBurner`.
pub struct IncenseBurner;

/// The generated id the class registers under (`RelicId::IncenseBurner`).
pub const ID: RelicId = RelicId::IncenseBurner;

// `new IncenseBurner()` (:12-14): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for IncenseBurner {
    /// Everything it creates (RelicAboveCreatureAction, ApplyPowerAction,
    /// IntangiblePlayerPower) is ported, and its acquisition's `onEquip`.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStart()` (:27-40): also at battle start (J:rooms/AbstractRoom.java:272). A
    /// counter still at -1 (never equipped: a spec's default) jumps to 1. Every sixth turn,
    /// Intangible 1 (source null) at the bottom. The increments are Java int arithmetic.
    fn at_turn_start(g: &mut Game, i: usize) {
        let r = &mut g.player.relics[i];
        if r.counter == -1 {
            r.counter = r.counter.wrapping_add(2);
        } else {
            r.counter = r.counter.wrapping_add(1);
        }
        if r.counter == 6 {
            r.counter = 0;
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let p = Creature::Player;
            let pw = intangible_player_power::new(p, 1);
            let a = ApplyPowerAction::new(g, Some(p), None, pw, 1);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    /// `onEquip()` (:22-24): `counter = 0` (the constructor's -1 reads as never counted). A combat
    /// spec grants relics without it (DESIGN §7.8 step 3) and may set the counter.
    fn on_equip(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:43-45): the constructor (`new`)
}
