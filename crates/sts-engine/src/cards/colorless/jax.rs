//! Java: com/megacrit/cardcrawl/cards/colorless/JAX.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::strength_power;

/// `JAX`.
pub struct JAX;

/// The generated id the class registers under (`CardId::JAX`).
pub const ID: CardId = CardId::JAX;

// `new JAX()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for JAX {
    /// Ported in full (M3 track X): everything it creates (LoseHPAction, ApplyPowerAction,
    /// StrengthPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36): 3 HP (the literal), then `magicNumber` Strength.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::LoseHP(LoseHPAction::new(p, p, 3)));
        let magic = g.cards[c].magic;
        let pw = strength_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
