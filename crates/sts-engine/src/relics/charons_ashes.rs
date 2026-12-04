//! Java: com/megacrit/cardcrawl/relics/CharonsAshes.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::cards::damage_info::create_damage_matrix;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `CharonsAshes`.
pub struct CharonsAshes;

/// The generated id the class registers under (`RelicId::CharonsAshes`).
pub const ID: RelicId = RelicId::CharonsAshes;

// `new CharonsAshes()` (:15-17): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for CharonsAshes {
    /// Everything it creates (DamageAllEnemiesAction, RelicAboveCreatureAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onExhaust(card)` (:25-36): 3 THORNS damage to every enemy (null source), at the top;
    /// then a placeholder at the top for each monster of `getCurrRoom().monsters.monsters` that
    /// is not dead (an enhanced-for), so the placeholders run first.
    fn on_exhaust(g: &mut Game, _i: usize, _card: CardRef) {
        // flash: cosmetic
        let damage = create_damage_matrix(g, 3, true);
        // AttackEffect.FIRE: cosmetic
        let a = DamageAllEnemiesAction::new(None, Some(damage), DamageType::Thorns, false);
        add_to_top(g, Action::DamageAllEnemies(a));
        let mut mi = 0;
        while let Some(m) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            if !g.mons.get(m).c.is_dead {
                add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   makeCopy (:39-41): the constructor (`new`)
}
