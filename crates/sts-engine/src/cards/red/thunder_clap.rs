//! Java: com/megacrit/cardcrawl/cards/red/ThunderClap.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::vulnerable_power;

/// `ThunderClap`.
pub struct ThunderClap;

/// The generated id the class registers under (`CardId::Thunderclap`).
pub const ID: CardId = CardId::Thunderclap;

// `new ThunderClap()` (:21-35): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ThunderClap {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:38-52): a VFX placeholder per monster not dead or escaped, the hit, then
    /// `ApplyPowerAction(mo, p, VulnerablePower(mo, 1, false), 1, true, NONE)` for **every**
    /// monster (a dead one's is dropped by the action itself; `isFast` changes nothing under
    /// FAST_MODE).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // Enhanced-for loops over `monsters` (:41-45, :49-51).
        let mut mi = 0;
        while let Some(mo) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            if !g.mons.get(mo).is_dead_or_escaped() {
                // VFXAction(LightningEffect, 0.05F)
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let card = &g.cards[c];
        let a = DamageAllEnemiesAction::new(
            Some(Creature::Player),
            md,
            card.damage_type_for_turn,
            false,
        );
        add_to_bottom(g, Action::DamageAllEnemies(a));
        let mut mi = 0;
        while let Some(mo) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            let t = Creature::Monster(mo);
            let v = vulnerable_power::new(g, t, 1, false);
            let a = ApplyPowerAction::new(g, Some(t), Some(Creature::Player), v, 1);
            add_to_bottom(g, Action::ApplyPower(a));
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
    }

    /// `upgrade()` (:55-60).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:63-65): the constructor (`new`)
}
