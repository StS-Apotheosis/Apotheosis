//! Java: com/megacrit/cardcrawl/cards/green/LegSweep.java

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
use crate::powers::weak_power;

/// `LegSweep`.
pub struct LegSweep;

/// The generated id the class registers under (`CardId::LegSweep`).
pub const ID: CardId = CardId::LegSweep;

// `new LegSweep()` (:16-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for LegSweep {
    /// Everything it creates (WeakPower through ApplyPowerAction, GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-37).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (magic, block) = (g.cards[c].magic, g.cards[c].block);
        let p = Some(Creature::Player);
        // :35
        let target = m.map(Creature::Monster);
        let owner = target.expect("Leg Sweep targets an enemy");
        let pw = weak_power::new(owner, magic, false);
        let a = ApplyPowerAction::new(g, target, p, pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
        // :36
        let a = GainBlockAction::new(p, p, block);
        add_to_bottom(g, Action::GainBlock(a));
    }

    /// `upgrade()` (:40-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
