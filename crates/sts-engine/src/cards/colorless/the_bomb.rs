//! Java: com/megacrit/cardcrawl/cards/colorless/TheBomb.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::the_bomb_power;

/// `TheBomb`.
pub struct TheBomb;

/// The generated id the class registers under (`CardId::TheBomb`).
pub const ID: CardId = CardId::TheBomb;

// `new TheBomb()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for TheBomb {
    /// Ported in full (M3 track X): everything it creates (ApplyPowerAction, TheBombPower) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34): `ApplyPowerAction(p, p, TheBombPower(p, 3, magicNumber), 3)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let magic = g.cards[c].magic;
        let pw = the_bomb_power::new(Creature::Player, 3, magic);
        let a = ApplyPowerAction::new(g, p, p, pw, 3);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:42-47).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 10);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:37-39): the constructor (`new`)
}
