//! Java: com/megacrit/cardcrawl/relics/TheSpecimen.java

use crate::actions::Action;
use crate::actions::common::apply_power_to_random_enemy_action::ApplyPowerToRandomEnemyAction;
use crate::actions::common::attack_damage_random_enemy_action::AttackEffect;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ids::{PowerId, RelicId};
use crate::monsters::{MonRef, monster_group};
use crate::powers::poison_power;
use crate::relics::RelicClass;

/// `TheSpecimen`.
pub struct TheSpecimen;

/// The generated id the class registers under (`RelicId::TheSpecimen`).
pub const ID: RelicId = RelicId::TheSpecimen;

// `new TheSpecimen()` (:16-18): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for TheSpecimen {
    /// Everything it creates (RelicAboveCreatureAction, ApplyPowerToRandomEnemyAction,
    /// PoisonPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onMonsterDeath(m)` (:26-41): a dying monster's Poison, while some monster is not dying,
    /// goes to a random enemy: `RelicAboveCreatureAction(m, this)` (cosmetic) and
    /// `ApplyPowerToRandomEnemyAction(player, new PoisonPower(null, player, amount), amount,
    /// false, POISON)`, both at the bottom. Java's `owner` is null until the action picks its
    /// target; `owner` is not optional here, so the player stands in (nothing reads it before
    /// the action sets it, and the dump has no owner).
    fn on_monster_death(g: &mut Game, _i: usize, m: MonRef) {
        let me = Creature::Monster(m);
        if let Some(pw) = creature::get_power(g, me, PowerId::Poison) {
            let amount = g.powers[pw].amount;
            if !monster_group::are_monsters_basically_dead(g) {
                // flash: cosmetic
                add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
                let poison = poison_power::new(Creature::Player, Creature::Player, amount);
                let a = ApplyPowerToRandomEnemyAction::new(
                    g,
                    Some(Creature::Player),
                    poison,
                    amount,
                    false,
                    AttackEffect::Poison,
                );
                add_to_bottom(g, Action::ApplyPowerToRandomEnemy(a));
            } else {
                // logger.info("no target for the specimen"): a log line
            }
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:21-23): text
    //   makeCopy (:44-46): the constructor (`new`)
}
