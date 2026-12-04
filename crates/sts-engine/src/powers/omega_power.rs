//! Java: com/megacrit/cardcrawl/powers/watcher/OmegaPower.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::create_damage_matrix;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `OmegaPower`.
pub struct OmegaPower;

/// The generated id the class registers under (`PowerId::OmegaPower`).
pub const ID: PowerId = PowerId::OmegaPower;

/// `new OmegaPower(owner, newAmount)` (:20-27).
pub fn new(owner: Creature, new_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = new_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for OmegaPower {
    /// Everything it creates (VFXAction, DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(isPlayer)` (:35-55): on the player's turn, a VFX slot per monster not dead
    /// or escaped, then a pure THORNS hit of `amount` on every monster (no source, the matrix
    /// built now, `isFast` true).
    fn at_end_of_turn(g: &mut Game, p: PowerRef, is_player: bool) {
        if is_player {
            // :37 flash: cosmetic
            // Enhanced-for loop over `monsters` (:39-47): `m != null` always holds here.
            let mut mi = 0;
            while let Some(mo) = g.mons.ref_at(mi) {
                let cme_len = g.mons.list.len();
                mi += 1;
                if !g.mons.get(mo).is_dead_or_escaped() {
                    // VFXAction(OmegaFlashEffect[, 0.2F]): a queue slot either way
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                }
                crate::cme_guard!(cme_len, g.mons.list.len(), mi);
            }
            let amount = g.powers[p].amount;
            let matrix = create_damage_matrix(g, amount, true);
            // AttackEffect.FIRE: cosmetic
            let a = DamageAllEnemiesAction::new(None, Some(matrix), DamageType::Thorns, true);
            add_to_bottom(g, Action::DamageAllEnemies(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:30-32): text
}
