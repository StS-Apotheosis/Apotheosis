//! Java: com/megacrit/cardcrawl/powers/CorpseExplosionPower.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::create_damage_matrix;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::PowerId;
use crate::monsters::monster_group;
use crate::powers::{Power, PowerClass, PowerRef};

/// `CorpseExplosionPower`.
pub struct CorpseExplosionPower;

/// The generated id the class registers under (`PowerId::CorpseExplosionPower`).
pub const ID: PowerId = PowerId::CorpseExplosionPower;

/// `new CorpseExplosionPower(owner)` (:17-25): amount 1, a DEBUFF.
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = 1;
    p.ty = PowerType::Debuff;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for CorpseExplosionPower {
    /// Everything it creates (DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onDeath()` (:28-39): while some monster is not dying and the owner's HP is at or below
    /// 0, a `DamageAllEnemiesAction(null, createDamageMatrix(maxHealth * amount, true), THORNS,
    /// FIRE)` at the bottom (no source; the attack effect is cosmetic). Java's int product
    /// wraps.
    fn on_death(g: &mut Game, p: PowerRef) {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        if !monster_group::are_monsters_basically_dead(g) && g.core(owner).hp <= 0 {
            let base_damage = g.core(owner).max_hp.wrapping_mul(amount);
            let matrix = create_damage_matrix(g, base_damage, true);
            let a = DamageAllEnemiesAction::new(None, Some(matrix), DamageType::Thorns, false);
            add_to_bottom(g, Action::DamageAllEnemies(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:42-48): text
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/CorpseExplosionPower.java:28-39): `onDeath` queues the owner's max HP
    //! times `amount` to all enemies, THORNS with no source, only while some monster is not
    //! dying and the owner's HP is at or below 0. Lockstep reaches the first two (a death with
    //! another monster alive; the last monster's death); every caller of `onDeath` runs it at
    //! HP 0 or below (J:monsters/AbstractMonster.java:1096-1098), so the HP arm is pinned here.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn on_death_deals_max_hp_times_amount_only_at_zero_hp_with_a_monster_left() {
        for (hp, dying, fires) in [(0, false, true), (5, false, false), (0, true, false)] {
            let mut g = start_combat(
                &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
                TraceOpts::NONE,
            )
            .unwrap();
            g.am.actions.clear();
            let m = Creature::Monster(g.mons.list[0].r);
            g.core_mut(m).hp = hp;
            g.core_mut(m).is_dying = dying;
            let mut pw = new(m);
            pw.amount = 2;
            let p = g.powers.alloc(pw);
            CorpseExplosionPower::on_death(&mut g, p);
            if !fires {
                assert!(g.am.actions.is_empty(), "hp {hp} dying {dying}");
                continue;
            }
            assert_eq!(g.am.actions.len(), 1);
            let Action::DamageAllEnemies(a) = &g.am.actions[0] else {
                panic!("a DamageAllEnemiesAction")
            };
            assert_eq!(a.base.source, None);
            assert_eq!(a.base.damage_type, Some(DamageType::Thorns));
            let want = g.core(m).max_hp * 2;
            assert_eq!(g.damage_arrays.get(a.damage.unwrap()), &[want]);
        }
    }
}
