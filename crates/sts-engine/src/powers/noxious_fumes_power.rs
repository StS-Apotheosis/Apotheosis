//! Java: com/megacrit/cardcrawl/powers/NoxiousFumesPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::monsters::monster_group;
use crate::powers::{Power, PowerClass, PowerRef, poison_power};

/// `NoxiousFumesPower`.
pub struct NoxiousFumesPower;

/// The generated id the class registers under (`PowerId::NoxiousFumes`).
pub const ID: PowerId = PowerId::NoxiousFumes;

/// `new NoxiousFumesPower(owner, poisonAmount)` (:16-23).
pub fn new(owner: Creature, poison_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = poison_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for NoxiousFumesPower {
    /// Everything it creates (Poison through ApplyPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurnPostDraw()` (:26-36).
    fn at_start_of_turn_post_draw(g: &mut Game, p: PowerRef) {
        // :27
        if !monster_group::are_monsters_basically_dead(g) {
            // :28 flash(): cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            // :30-34: queueing changes no monster, so the room's list is read first
            let targets: Vec<Creature> = g
                .mons
                .list
                .iter()
                .filter(|m| !m.c.is_dead && !m.c.is_dying)
                .map(|m| Creature::Monster(m.r))
                .collect();
            for m in targets {
                let pw = poison_power::new(m, owner, amount);
                let a = ApplyPowerAction::new(g, Some(m), Some(owner), pw, amount);
                add_to_bottom(g, Action::ApplyPower(a));
            }
        }
    }

    /// `stackPower(stackAmount)` (:39-42).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // :40 fontScale: cosmetic
        let pw = &mut g.powers[p];
        pw.amount = pw.amount.wrapping_add(amount);
    }

    // Overrides with no logic to port:
    //   updateDescription (:45-47): text
}
