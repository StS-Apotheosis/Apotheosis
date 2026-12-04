//! Java: com/megacrit/cardcrawl/powers/watcher/MentalFortressPower.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `MentalFortressPower`.
pub struct MentalFortressPower;

/// The generated id the class registers under (`PowerId::Controlled`).
pub const ID: PowerId = PowerId::Controlled;

/// `new MentalFortressPower(owner, amount)` (:14-21).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for MentalFortressPower {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onChangeStance(oldStance, newStance)` (:29-34): block at the bottom when the stance's
    /// id changes (`ChangeStanceAction` calls it only then).
    fn on_change_stance(
        g: &mut Game,
        p: PowerRef,
        old_stance: crate::generated::ids::StanceId,
        new_stance: crate::generated::ids::StanceId,
    ) {
        if old_stance != new_stance {
            // flash: cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let a = GainBlockAction::new(Some(owner), Some(owner), amount);
            add_to_bottom(g, Action::GainBlock(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:24-26): text
}
