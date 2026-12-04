//! Java: com/megacrit/cardcrawl/powers/CombustPower.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::create_damage_matrix;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::monsters::monster_group;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `CombustPower`.
pub struct CombustPower;

/// The generated id the class registers under (`PowerId::Combust`).
pub const ID: PowerId = PowerId::Combust;

crate::java_fields! {
    /// J:powers/CombustPower.java:17
    pub struct Fields {
        hp_loss: i32 = "hpLoss",
    }
}

/// `new CombustPower(owner, hpLoss, damageAmount)` (:19-27).
pub fn new(owner: Creature, hp_loss: i32, damage_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = damage_amount;
    p.data = PowerData::Combust(Fields { hp_loss });
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for CombustPower {
    /// Everything it creates (LoseHPAction, DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atEndOfTurn(isPlayer)` (:30-40): both to the bottom, the HP loss first; the damage
    /// matrix is built now (pure: no `applyPowers`), one entry per room monster, and the
    /// action's source is null.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        if !monster_group::are_monsters_basically_dead(g) {
            // flash: cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let hp_loss = Self::f(g, p).hp_loss;
            // AttackEffect.FIRE: cosmetic
            let a = LoseHPAction::new(Some(owner), Some(owner), hp_loss);
            add_to_bottom(g, Action::LoseHP(a));
            let damage = create_damage_matrix(g, amount, true);
            let a = DamageAllEnemiesAction::new(None, Some(damage), DamageType::Thorns, false);
            add_to_bottom(g, Action::DamageAllEnemies(a));
        }
    }

    /// `stackPower(stackAmount)` (:43-47): no `amount == -1` guard, and `hpLoss` goes up by one
    /// per stack whatever the amount.
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // fontScale: cosmetic
        let pw = &mut g.powers[p];
        pw.amount = pw.amount.wrapping_add(amount);
        let f = Self::f_mut(g, p);
        f.hp_loss = f.hp_loss.wrapping_add(1);
    }

    // Overrides with no logic to port:
    //   updateDescription (:50-52): text
}
