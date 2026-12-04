//! Java: com/megacrit/cardcrawl/relics/PenNib.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::{CardRef, card_group};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::powers::pen_nib_power;
use crate::relics::RelicClass;

/// `PenNib`.
pub struct PenNib;

/// The generated id the class registers under (`RelicId::PenNib`).
pub const ID: RelicId = RelicId::PenNib;

// `new PenNib()` (:14-17): `Relic::make_copy` builds the object from the jar dump, whose
// `counter` is the constructor's 0; there are no other field initialisers.

/// `ApplyPowerAction(p, p, new PenNibPower(p, 1), 1, true)` at the bottom (`isFast` changes
/// nothing under FAST_MODE).
fn apply_pen_nib_power(g: &mut Game) {
    let p = Some(Creature::Player);
    let power = pen_nib_power::new(Creature::Player, 1);
    let a = ApplyPowerAction::new(g, p, p, power, 1);
    add_to_bottom(g, Action::ApplyPower(a));
}

impl RelicClass for PenNib {
    /// Everything it creates (PenNibPower, ApplyPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:25-40): every Attack counts (`counter++` is Java int
    /// arithmetic; the counter is never reset at battle start, so it carries a spec's value into
    /// the combat). The tenth resets it; the ninth queues a RelicAbove placeholder and the
    /// PenNibPower, at the bottom, after `hand.refreshHandLayout()` (whose logic is the relics'
    /// `onRefreshHand`).
    fn on_use_card(g: &mut Game, i: usize, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack {
            let r = &mut g.player.relics[i];
            r.counter = r.counter.wrapping_add(1);
            if r.counter == 10 {
                r.counter = 0;
                // flash, pulse = false: cosmetic
            } else if r.counter == 9 {
                // beginPulse, pulse = true: render state
                card_group::refresh_hand_layout(g);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
                apply_pen_nib_power(g);
            }
        }
    }

    /// `atBattleStart()` (:43-50): a counter of 9 carried into the combat applies the power now.
    fn at_battle_start(g: &mut Game, i: usize) {
        if g.player.relics[i].counter == 9 {
            // beginPulse, pulse = true: render state
            card_group::refresh_hand_layout(g);
            apply_pen_nib_power(g);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   makeCopy (:53-55): the constructor (`new`)
}
