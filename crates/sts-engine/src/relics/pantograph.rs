//! Java: com/megacrit/cardcrawl/relics/Pantograph.java

use crate::actions::Action;
use crate::actions::common::heal_action::HealAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::EnemyType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Pantograph`.
pub struct Pantograph;

/// The generated id the class registers under (`RelicId::Pantograph`).
pub const ID: RelicId = RelicId::Pantograph;

// `new Pantograph()` (:12-14): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for Pantograph {
    /// Everything it creates (HealAction, RelicAboveCreatureAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:22-31): with a BOSS-type monster in the group, a 25 HP heal
    /// (`HealAction(p, p, 25, 0.0F)`) and a placeholder above it, both at the top, once.
    fn at_battle_start(g: &mut Game, _i: usize) {
        let mut mi = 0;
        while let Some(m) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            if g.mons.get(m).ty == EnemyType::Boss {
                // flash: cosmetic
                let p = Some(Creature::Player);
                add_to_top(g, Action::Heal(HealAction::with_duration(p, p, 25, 0.0)));
                add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
                return;
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:34-36): the constructor (`new`)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:relics/Pantograph.java:22-31): the BOSS-type branch, which no ported
    //! encounter reaches yet: the heal and the placeholder above it, once however many bosses.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::relics;
    use crate::spec::{CombatSpec, RelicEntry, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let mut s = CombatSpec::ironclad_starter(5, EncounterId::Louse2);
        s.relics.push(RelicEntry {
            id: ID,
            counter: None,
            used_up: None,
            grayscale: None,
            card: None,
        });
        let mut g = start_combat(&s, TraceOpts::NONE).unwrap();
        g.am.actions.clear();
        g
    }

    #[test]
    fn a_boss_type_monster_heals_25_once() {
        let mut g = game();
        relics::at_battle_start(&mut g, 1);
        assert!(g.am.actions.is_empty(), "no BOSS-type monster: nothing");
        g.mons.list[0].ty = EnemyType::Boss;
        g.mons.list[1].ty = EnemyType::Boss;
        relics::at_battle_start(&mut g, 1);
        assert_eq!(g.am.actions.len(), 2, "one heal however many bosses");
        assert!(g.am.actions[0].is_cosmetic());
        let Action::Heal(h) = &g.am.actions[1] else {
            panic!("{:?}", g.am.actions[1]);
        };
        assert_eq!(h.base.amount, 25);
        assert_eq!((h.base.duration, h.base.start_duration), (0.0, 0.0));
        assert_eq!(h.base.target, Some(Creature::Player));
    }
}
