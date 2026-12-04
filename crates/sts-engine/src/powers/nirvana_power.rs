//! Java: com/megacrit/cardcrawl/powers/watcher/NirvanaPower.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `NirvanaPower`.
pub struct NirvanaPower;

/// The generated id the class registers under (`PowerId::Nirvana`).
pub const ID: PowerId = PowerId::Nirvana;

/// `new NirvanaPower(owner, amt)` (:13-20).
pub fn new(owner: Creature, amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for NirvanaPower {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onScry()` (:28-31): `new GainBlockAction(owner, amount)` (the two-argument form: no
    /// source) at the bottom. `ScryAction` calls it on its first call, before the empty-pile
    /// return.
    fn on_scry(g: &mut Game, p: PowerRef) {
        // flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let a = GainBlockAction::with_target(Some(owner), amount);
        add_to_bottom(g, Action::GainBlock(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:23-25): text
}
