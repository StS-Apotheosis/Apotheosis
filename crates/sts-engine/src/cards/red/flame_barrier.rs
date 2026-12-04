//! Java: com/megacrit/cardcrawl/cards/red/FlameBarrier.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::flame_barrier_power;

/// `FlameBarrier`.
pub struct FlameBarrier;

/// The generated id the class registers under (`CardId::FlameBarrier`).
pub const ID: CardId = CardId::FlameBarrier;

// `new FlameBarrier()` (:19-34): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for FlameBarrier {
    /// Everything it creates (VFXAction, GainBlockAction, ApplyPowerAction, FlameBarrierPower)
    /// is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:37-46).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :38-42 VFXAction(p, FlameBarrierEffect, 0.1F under FAST_MODE, else 0.5F): one queue
        // slot either way
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let (block, magic) = (g.cards[c].block, g.cards[c].magic);
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
        let fb = flame_barrier_power::new(Creature::Player, magic);
        let a = ApplyPowerAction::new(g, p, p, fb, magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:49-55).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 4);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:58-60): the constructor (`new`)
}
