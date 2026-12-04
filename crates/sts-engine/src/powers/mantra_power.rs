//! Java: com/megacrit/cardcrawl/powers/watcher/MantraPower.java

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::{PowerId, StanceId};
use crate::powers::{Power, PowerClass, PowerData, PowerRef, abstract_power};

/// `MantraPower`.
pub struct MantraPower;

/// The generated id the class registers under (`PowerId::Mantra`).
pub const ID: PowerId = PowerId::Mantra;

crate::java_fields! {
    /// J:powers/watcher/MantraPower.java:14
    pub struct Fields {
        prayer_required: i32 = "PRAYER_REQUIRED",
    }
}

/// `new MantraPower(owner, amount)` (:16-25): a BUFF, and `actionManager.mantraGained +=
/// amount` (:24) at construction: every card that builds the power counts, whether its
/// `ApplyPowerAction` then adds the object or stacks an existing one.
pub fn new(g: &mut Game, owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Buff;
    // :14 `private final int PRAYER_REQUIRED = 10`, the field initialiser.
    p.data = PowerData::Mantra(Fields {
        prayer_required: 10,
    });
    g.am.mantra_gained = g.am.mantra_gained.wrapping_add(amount);
    p
}

impl PowerClass for MantraPower {
    /// Everything it creates (ChangeStanceAction, DivinityStance, RemoveSpecificPowerAction)
    /// is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `stackPower(stackAmount)` (:38-47): the base stack, then at 10 or more (the compiler
    /// inlined `PRAYER_REQUIRED`) Divinity on top of the queue and ten less; with nothing left
    /// the power's removal on top of that, so the removal runs first.
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        abstract_power::stack_power(g, p, amount);
        if g.powers[p].amount >= 10 {
            let a = ChangeStanceAction::new(StanceId::Divinity);
            add_to_top(g, Action::ChangeStance(a));
            g.powers[p].amount -= 10;
            if g.powers[p].amount <= 0 {
                let owner = g.powers[p].owner;
                let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
                add_to_top(g, Action::RemoveSpecificPower(a));
            }
        }
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:28-30): sound
    //   updateDescription (:33-35): text
}
