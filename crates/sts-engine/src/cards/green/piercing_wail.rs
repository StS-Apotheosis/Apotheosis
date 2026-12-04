//! Java: com/megacrit/cardcrawl/cards/green/PiercingWail.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::creature::has_power;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::generated::ids::PowerId;
use crate::monsters::MonRef;
use crate::powers::{gain_strength_power, strength_power};

/// `PiercingWail`.
pub struct PiercingWail;

/// The generated id the class registers under (`CardId::PiercingWail`).
pub const ID: CardId = CardId::PiercingWail;

// `new PiercingWail()` (:22-37): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for PiercingWail {
    /// Everything it creates (SFXAction, VFXAction, StrengthPower and GainStrengthPower through ApplyPowerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:40-59).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        // :41
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // :42-46 VFXAction(p, ShockWaveEffect, 0.3F or 1.5F): a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :48-50 an enhanced-for over `monsters.monsters`; `isFast` changes nothing under
        // FAST_MODE and the attack effect is cosmetic.
        let mut i = 0;
        while i < g.mons.list.len() {
            let cme_len = g.mons.list.len();
            let mo = Creature::Monster(g.mons.list[i].r);
            let pw = strength_power::new(mo, -magic);
            let a = ApplyPowerAction::new(g, Some(mo), p, pw, -magic);
            add_to_bottom(g, Action::ApplyPower(a));
            i += 1;
            crate::cme_guard!(cme_len, g.mons.list.len(), i);
        }
        // :52-58: `hasPower("Artifact")` is read now, as the actions are queued
        let mut i = 0;
        while i < g.mons.list.len() {
            let cme_len = g.mons.list.len();
            let mo = Creature::Monster(g.mons.list[i].r);
            if !has_power(g, mo, PowerId::Artifact) {
                let pw = gain_strength_power::new(mo, magic);
                let a = ApplyPowerAction::new(g, Some(mo), p, pw, magic);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            i += 1;
            crate::cme_guard!(cme_len, g.mons.list.len(), i);
        }
    }

    /// `upgrade()` (:62-67).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:70-72): the constructor (`new`)
}
