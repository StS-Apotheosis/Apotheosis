//! Java: com/megacrit/cardcrawl/powers/AfterImagePower.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::powers::{Power, PowerClass, PowerRef};

/// `AfterImagePower`.
pub struct AfterImagePower;

/// The generated id the class registers under (`PowerId::AfterImage`).
pub const ID: PowerId = PowerId::AfterImage;

/// `new AfterImagePower(owner, amount)` (:16-23).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for AfterImagePower {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:31-39).
    fn on_use_card(g: &mut Game, p: PowerRef, _card: CardRef, _action: &mut UseCardAction) {
        // :32-36: FAST_MODE is pinned on, so the four-argument form with `superFast = true`
        // (J:actions/common/GainBlockAction.java:35-40: both durations become ACTION_DUR_XFAST)
        let amount = g.powers[p].amount;
        let mut a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), amount);
        a.base.start_duration = ACTION_DUR_XFAST;
        a.base.duration = ACTION_DUR_XFAST;
        add_to_bottom(g, Action::GainBlock(a));
        // :38 flash: cosmetic
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-28): text
}
