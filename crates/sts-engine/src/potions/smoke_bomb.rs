//! Java: com/megacrit/cardcrawl/potions/SmokeBomb.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::creature::has_power;
use crate::game::Game;
use crate::generated::enums::{EnemyType, RoomPhase};
use crate::generated::ids::PotionId;
use crate::generated::ids::PowerId;
use crate::potions::{self, PotionClass};
use crate::ui::end_turn_button;

/// `SmokeBomb`.
pub struct SmokeBomb;

/// The generated id the class registers under (`PotionId::SmokeBomb`).
pub const ID: PotionId = PotionId::SmokeBomb;

// `new SmokeBomb()` (:17-22): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for SmokeBomb {
    /// Ported in full (the player's escape is M1's R-ESCAPE path).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:25-36).
    fn use_(g: &mut Game, _slot: usize, _target: Option<Creature>) {
        // target = AbstractDungeon.player
        if g.room.phase == RoomPhase::Combat {
            g.room.smoked = true;
            // VFXAction(SmokeBombEffect)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
            // hideHealthBar: display
            g.player.c.is_escaping = true;
            g.player.c.flip_horizontal = !g.player.c.flip_horizontal;
            end_turn_button::disable(g);
            // escapeTimer = 2.5F: the escape finalises at the next release point instead
            // (R-ESCAPE, DESIGN §4.8; `abstract_player::update`).
        }
    }

    /// `canUse()` (:39-55).
    fn can_use(g: &Game, _slot: usize) -> bool {
        if potions::base_can_use(g) {
            // A for-each over `getCurrRoom().monsters.monsters` that only reads.
            for m in &g.mons.list {
                if has_power(g, Creature::Monster(m.r), PowerId::BackAttack) {
                    return false;
                }
                if m.ty == EnemyType::Boss {
                    return false;
                }
            }
            true
        } else {
            false
        }
    }

    // Overrides with no logic to port:
    //   getPotency (:58-60): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:63-65): the constructor (`new`)
}
