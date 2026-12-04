//! Java: com/megacrit/cardcrawl/cards/purple/Swivel.java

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
use crate::powers::free_attack_power;

/// `Swivel`.
pub struct Swivel;

/// The generated id the class registers under (`CardId::Swivel`).
pub const ID: CardId = CardId::Swivel;

// `new Swivel()` (:16-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Swivel {
    /// Everything it creates (GainBlockAction, ApplyPowerAction, FreeAttackPower) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-36).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let p = Some(Creature::Player);
        let a = GainBlockAction::new(p, p, block);
        add_to_bottom(g, Action::GainBlock(a));
        let pw = free_attack_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, p, p, pw, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:39-44).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:47-49): the constructor (`new`)
}
