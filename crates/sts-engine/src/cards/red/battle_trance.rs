//! Java: com/megacrit/cardcrawl/cards/red/BattleTrance.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::no_draw_power;

/// `BattleTrance`.
pub struct BattleTrance;

/// The generated id the class registers under (`CardId::BattleTrance`).
pub const ID: CardId = CardId::BattleTrance;

// `new BattleTrance()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for BattleTrance {
    /// Everything it creates (DrawCardAction, ApplyPowerAction, NoDrawPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36). The three-argument `ApplyPowerAction` stacks by the power's own
    /// `amount` (J:actions/common/ApplyPowerAction.java:88-90): -1 for No Draw.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        let d = DrawCardAction::new(g, p, magic, false);
        add_to_bottom(g, Action::DrawCard(d));
        let nd = no_draw_power::new(Creature::Player);
        let amount = nd.amount;
        let a = ApplyPowerAction::new(g, p, p, nd, amount);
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
