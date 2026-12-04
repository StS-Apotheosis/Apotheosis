//! Java: com/megacrit/cardcrawl/relics/Shuriken.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::powers::strength_power;
use crate::relics::RelicClass;

/// `Shuriken`.
pub struct Shuriken;

/// The generated id the class registers under (`RelicId::Shuriken`).
pub const ID: RelicId = RelicId::Shuriken;

// `new Shuriken()` (:15-17): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Shuriken {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStart()` (:25-27).
    fn at_turn_start(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    /// `onUseCard(card, action)` (:30-40): every third Attack of a turn (`counter % 3 == 0`,
    /// Java's truncating `%`; `counter++` is Java int arithmetic) resets the counter and queues a
    /// RelicAbove placeholder, then `ApplyPowerAction(p, p, StrengthPower(p, 1), 1)`, at the
    /// bottom.
    fn on_use_card(g: &mut Game, i: usize, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack {
            let r = &mut g.player.relics[i];
            r.counter = r.counter.wrapping_add(1);
            if r.counter % 3 == 0 {
                r.counter = 0;
                // flash: cosmetic
                add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
                let p = strength_power::new(Creature::Player, 1);
                let a =
                    ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
            }
        }
    }

    /// `onVictory()` (:43-45).
    fn on_victory(g: &mut Game, i: usize) {
        g.player.relics[i].counter = -1;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   makeCopy (:48-50): the constructor (`new`)
}
