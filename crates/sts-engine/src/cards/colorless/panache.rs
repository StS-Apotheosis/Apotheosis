//! Java: com/megacrit/cardcrawl/cards/colorless/Panache.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::panache_power;

/// `Panache`.
pub struct Panache;

/// The generated id the class registers under (`CardId::Panache`).
pub const ID: CardId = CardId::Panache;

// `new Panache()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Panache {
    /// Ported in full (M3 track X): everything it creates (ApplyPowerAction, PanachePower) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `ApplyPowerAction(p, p, PanachePower(p, magicNumber), magicNumber)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let magic = g.cards[c].magic;
        let pw = panache_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
