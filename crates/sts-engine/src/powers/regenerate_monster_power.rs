//! Java: com/megacrit/cardcrawl/powers/RegenerateMonsterPower.java
//!
//! Awakened One's Regenerate (Act 3): a heal of `amount` at the end of every turn while its
//! owner is neither half-dead, dying nor dead (so not between the phase-1 death and the
//! rebirth). The amount is public.

use crate::actions::Action;
use crate::actions::common::heal_action::HealAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::monsters::MonRef;
use crate::powers::{Power, PowerClass, PowerCtor, PowerRef};

/// `RegenerateMonsterPower`.
pub struct RegenerateMonsterPower;

/// The generated id the class registers under (`PowerId::Regenerate`).
pub const ID: PowerId = PowerId::Regenerate;

/// `new RegenerateMonsterPower(owner, regenAmt)` (:14-22): a BUFF; the owner is a monster.
pub fn new(owner: MonRef, regen_amt: i32) -> Power {
    let mut p = Power::base(ID, Creature::Monster(owner));
    p.amount = regen_amt;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Buff;
    p
}

impl PowerClass for RegenerateMonsterPower {
    /// It creates HealAction, ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// [`PowerClass::ctor`]: `new RegenerateMonsterPower(m, regenAmt)` for the burning
    /// elite's buff (J:rooms/MonsterRoomElite.java:49-53; the owner is a monster).
    fn ctor() -> Option<PowerCtor> {
        Some(PowerCtor(|owner, amount| match owner {
            Creature::Monster(m) => new(m, amount),
            Creature::Player => unreachable!("RegenerateMonsterPower's owner is a monster"),
        }))
    }

    /// `atEndOfTurn(isPlayer)` (:30-35): the flash is display; unless the owner is half-dead,
    /// dying or dead, `HealAction(owner, owner, amount)` at the bottom.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let c = g.core(owner);
        if !c.half_dead && !c.is_dying && !c.is_dead {
            let a = HealAction::new(Some(owner), Some(owner), amount);
            add_to_bottom(g, Action::Heal(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-27): text
}
