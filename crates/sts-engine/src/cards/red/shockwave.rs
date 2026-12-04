//! Java: com/megacrit/cardcrawl/cards/red/Shockwave.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::{vulnerable_power, weak_power};

/// `Shockwave`.
pub struct Shockwave;

/// The generated id the class registers under (`CardId::Shockwave`).
pub const ID: CardId = CardId::Shockwave;

// `new Shockwave()` (:18-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Shockwave {
    /// Everything it creates (ApplyPowerAction, WeakPower, VulnerablePower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-43): Weak then Vulnerable for each monster of the room's list in turn,
    /// dead or alive (the action skips a dead or escaped target). `isFast` changes nothing under
    /// FAST_MODE, and the attack effect is cosmetic.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :37 an enhanced-for over `monsters.monsters`.
        let mut i = 0;
        while i < g.mons.list.len() {
            let cme_len = g.mons.list.len();
            let mo = Creature::Monster(g.mons.list[i].r);
            let magic = g.cards[c].magic;
            let p = Some(Creature::Player);
            let w = weak_power::new(mo, magic, false);
            let a = ApplyPowerAction::new(g, Some(mo), p, w, magic);
            add_to_bottom(g, Action::ApplyPower(a));
            let v = vulnerable_power::new(g, mo, magic, false);
            let a = ApplyPowerAction::new(g, Some(mo), p, v, magic);
            add_to_bottom(g, Action::ApplyPower(a));
            i += 1;
            crate::cme_guard!(cme_len, g.mons.list.len(), i);
        }
    }

    /// `upgrade()` (:46-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:54-56): the constructor (`new`)
}
