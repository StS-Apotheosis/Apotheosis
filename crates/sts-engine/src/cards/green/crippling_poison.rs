//! Java: com/megacrit/cardcrawl/cards/green/CripplingPoison.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::monsters::monster_group;
use crate::powers::{poison_power, weak_power};

/// `CripplingPoison`.
pub struct CripplingPoison;

/// The generated id the class registers under (`CardId::CripplingPoison`).
pub const ID: CardId = CardId::CripplingPoison;

// `new CripplingPoison()` (:17-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for CripplingPoison {
    /// Everything it creates (ApplyPowerAction, PoisonPower, WeakPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-46).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :36
        if !monster_group::are_monsters_basically_dead(g) {
            // :37 flash: cosmetic
            // :39, an enhanced-for over `monsters.monsters`
            let magic = g.cards[c].magic;
            let mut i = 0;
            while i < g.mons.list.len() {
                let cme_len = g.mons.list.len();
                let (mr, dead, dying) = {
                    let mo = &g.mons.list[i];
                    (mo.r, mo.c.is_dead, mo.c.is_dying)
                };
                // :40
                if !dead && !dying {
                    let mo = Creature::Monster(mr);
                    // :41
                    let pw = poison_power::new(mo, Creature::Player, magic);
                    let a = ApplyPowerAction::new(g, Some(mo), Some(Creature::Player), pw, magic);
                    add_to_bottom(g, Action::ApplyPower(a));
                    // :42
                    let w = weak_power::new(mo, 2, false);
                    let a = ApplyPowerAction::new(g, Some(mo), Some(Creature::Player), w, 2);
                    add_to_bottom(g, Action::ApplyPower(a));
                }
                i += 1;
                crate::cme_guard!(cme_len, g.mons.list.len(), i);
            }
        }
    }

    /// `upgrade()` (:49-54).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:57-59): the constructor (`new`)
}
