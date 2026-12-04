//! Java: com/megacrit/cardcrawl/cards/blue/ThunderStrike.java

use crate::actions::Action;
use crate::actions::defect::new_thunder_strike_action::NewThunderStrikeAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;

/// The Lightning orbs of `actionManager.orbsChanneledThisCombat` (the loops at :39-43 and
/// :58-62 count `o instanceof Lightning`; the engine keeps the list as a count per orb class,
/// `orbs::OrbCounts`).
fn lightning_channeled_this_combat(g: &Game) -> i32 {
    g.am.orbs_channeled_this_combat.of(OrbId::Lightning)
}

/// `ThunderStrike`.
pub struct ThunderStrike;

/// The generated id the class registers under (`CardId::ThunderStrike`).
pub const ID: CardId = CardId::ThunderStrike;

// `new ThunderStrike()` (:17-33): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ThunderStrike {
    /// Everything it creates (NewThunderStrikeAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:36-50).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :37-45
        g.cards[c].base_magic = 0;
        for _ in 0..lightning_channeled_this_combat(g) {
            g.cards[c].base_magic += 1;
        }
        g.cards[c].magic = g.cards[c].base_magic;
        // :47-49, `magicNumber` read at each test.
        let mut i = 0;
        while i < g.cards[c].magic {
            let a = NewThunderStrikeAction::new(c);
            add_to_bottom(g, Action::NewThunderStrike(a));
            i += 1;
        }
    }

    /// `applyPowers()` (:53-68).
    fn apply_powers(g: &mut Game, c: CardRef) {
        // :54
        abstract_card::apply_powers_base(g, c);
        // :55-62: `magicNumber` stays 0 (only the base counts the Lightning orbs).
        g.cards[c].base_magic = 0;
        g.cards[c].magic = 0;
        for _ in 0..lightning_channeled_this_combat(g) {
            g.cards[c].base_magic += 1;
        }
        // :64-67, `rawDescription` and `initializeDescription()`: text
    }

    /// `onMoveToDiscard()` (:71-74).
    fn on_move_to_discard(_g: &mut Game, _c: CardRef) {
        // :72-73, `rawDescription` and `initializeDescription()`: text
    }

    /// `calculateCardDamage(mo)` (:77-84).
    fn calculate_card_damage(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
        // :78
        abstract_card::calculate_card_damage_base(g, c, mo);
        // :79-83, `rawDescription` and `initializeDescription()`: text
    }

    /// `upgrade()` (:87-92).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:95-97): the constructor (`new`)
}
