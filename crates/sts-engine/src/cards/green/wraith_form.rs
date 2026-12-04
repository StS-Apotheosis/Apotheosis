//! Java: com/megacrit/cardcrawl/cards/green/WraithForm.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::{intangible_player_power, wraith_form_power};

/// `WraithForm`.
pub struct WraithForm;

/// The generated id the class registers under (`CardId::WraithFormV2`).
pub const ID: CardId = CardId::WraithFormV2;

// `new WraithForm()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for WraithForm {
    /// Everything it creates (ApplyPowerAction, IntangiblePlayerPower, WraithFormPower) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let power = intangible_player_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(
            g,
            Some(Creature::Player),
            Some(Creature::Player),
            power,
            magic,
        );
        add_to_bottom(g, Action::ApplyPower(a));
        let power = wraith_form_power::new(Creature::Player, -1);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), power, -1);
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
