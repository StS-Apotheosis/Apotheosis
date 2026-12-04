//! Java: com/megacrit/cardcrawl/cards/blue/Equilibrium.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::equilibrium_power;

/// `Equilibrium`.
pub struct Equilibrium;

/// The generated id the class registers under (`CardId::Undo`).
pub const ID: CardId = CardId::Undo;

// `new Equilibrium()` (:16-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Equilibrium {
    /// Everything it creates (GainBlockAction, ApplyPowerAction, EquilibriumPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-37).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let (block, magic) = (g.cards[c].block, g.cards[c].magic);
        let p = Some(Creature::Player);
        let a = GainBlockAction::new(p, p, block);
        add_to_bottom(g, Action::GainBlock(a));
        let pw = equilibrium_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:40-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
