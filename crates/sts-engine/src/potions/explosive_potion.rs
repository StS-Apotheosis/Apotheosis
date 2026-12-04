//! Java: com/megacrit/cardcrawl/potions/ExplosivePotion.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::create_damage_matrix;
use crate::creature::Creature;
use crate::creature::is_dead_or_escaped;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `ExplosivePotion`.
pub struct ExplosivePotion;

/// The generated id the class registers under (`PotionId::ExplosivePotion`).
pub const ID: PotionId = PotionId::ExplosivePotion;

// `new ExplosivePotion()` (:20-23): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for ExplosivePotion {
    /// Everything it creates (the VFX and Wait placeholders, DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:34-45).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // A for-each over `getMonsters().monsters` that only queues.
        for i in 0..g.mons.list.len() {
            let m = Creature::Monster(g.mons.list[i].r);
            if !is_dead_or_escaped(g, m) {
                // VFXAction(ExplosionSmallEffect, 0.1F)
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
            }
        }
        // WaitAction(0.5F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
        let potency = potions::potency(g, slot);
        let matrix = create_damage_matrix(g, potency, true);
        // `new DamageAllEnemiesAction(null, matrix, NORMAL, NONE)`: no source.
        let a = DamageAllEnemiesAction::new(None, Some(matrix), DamageType::Normal, false);
        add_to_bottom(g, Action::DamageAllEnemies(a));
    }

    // Overrides with no logic to port:
    //   initializeData (:26-31): text and potency (`getPotency`)
    //   getPotency (:48-50): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:53-55): the constructor (`new`)
}
