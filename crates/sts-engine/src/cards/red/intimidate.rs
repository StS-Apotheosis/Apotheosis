//! Java: com/megacrit/cardcrawl/cards/red/Intimidate.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::weak_power;

/// `Intimidate`.
pub struct Intimidate;

/// The generated id the class registers under (`CardId::Intimidate`).
pub const ID: CardId = CardId::Intimidate;

// `new Intimidate()` (:20-35): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Intimidate {
    /// Everything it creates (SFXAction, VFXAction, ApplyPowerAction, WeakPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:38-45): one application per monster of the room's list, dead or alive (the
    /// action skips a dead or escaped target). `isFast` changes nothing under FAST_MODE
    /// (`startingDuration` 0.1F either way), and the attack effect is cosmetic.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // :40 VFXAction(p, IntimidateEffect, 1.0F): a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :42 an enhanced-for over `monsters.monsters`.
        let mut i = 0;
        while i < g.mons.list.len() {
            let cme_len = g.mons.list.len();
            let mo = Creature::Monster(g.mons.list[i].r);
            let magic = g.cards[c].magic;
            let w = weak_power::new(mo, magic, false);
            let a = ApplyPowerAction::new(g, Some(mo), Some(Creature::Player), w, magic);
            add_to_bottom(g, Action::ApplyPower(a));
            i += 1;
            crate::cme_guard!(cme_len, g.mons.list.len(), i);
        }
    }

    /// `upgrade()` (:48-53).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:56-58): the constructor (`new`)
}
