//! Java: com/megacrit/cardcrawl/relics/CaptainsWheel.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `CaptainsWheel`.
pub struct CaptainsWheel;

/// The generated id the class registers under (`RelicId::CaptainsWheel`).
pub const ID: RelicId = RelicId::CaptainsWheel;

// `new CaptainsWheel()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for CaptainsWheel {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:21-23).
    fn at_battle_start(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    /// `atTurnStart()` (:26-38): counts turns while not grayscale (a spec's `grayscale` stays:
    /// the class has no `justEnteredRoom`); at 3, 18 block at the bottom, then `counter = -1`
    /// and grayscale for the rest of the combat. `counter++` is Java int arithmetic.
    fn at_turn_start(g: &mut Game, i: usize) {
        let r = &mut g.player.relics[i];
        if !r.grayscale {
            r.counter = r.counter.wrapping_add(1);
        }
        if r.counter == 3 {
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), 18);
            add_to_bottom(g, Action::GainBlock(a));
            let r = &mut g.player.relics[i];
            r.counter = -1;
            r.grayscale = true;
        }
    }

    /// `onVictory()` (:41-44).
    fn on_victory(g: &mut Game, i: usize) {
        let r = &mut g.player.relics[i];
        r.counter = -1;
        r.grayscale = false;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:47-49): the constructor (`new`)
}
