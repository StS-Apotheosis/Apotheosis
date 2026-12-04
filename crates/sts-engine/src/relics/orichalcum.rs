//! Java: com/megacrit/cardcrawl/relics/Orichalcum.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::num::jfloor;
use crate::relics::{RelicClass, RelicData};

/// `Orichalcum`.
pub struct Orichalcum;

/// The generated id the class registers under (`RelicId::Orichalcum`).
pub const ID: RelicId = RelicId::Orichalcum;

crate::java_fields! {
    /// J:relics/Orichalcum.java:11
    pub struct Fields {
        trigger: bool = "trigger",
    }
}

// `new Orichalcum()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Orichalcum {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers: `trigger = false` (:11). Nothing in the jar sets it `true`.
    fn new_data() -> RelicData {
        RelicData::Orichalcum(Fields { trigger: false })
    }

    /// `onPlayerEndTurn()` (:23-31): no block (or `trigger`) queues 6 block on top, then a
    /// RelicAbove placeholder above it.
    fn on_player_end_turn(g: &mut Game, i: usize) {
        if g.player.c.block == 0 || Self::f(g, i).trigger {
            Self::f_mut(g, i).trigger = false;
            // flash, stopPulse: cosmetic
            let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), 6);
            add_to_top(g, Action::GainBlock(a));
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        }
    }

    /// `atTurnStart()` (:34-39): `beginLongPulse` is render state.
    fn at_turn_start(g: &mut Game, i: usize) {
        Self::f_mut(g, i).trigger = false;
    }

    /// `onPlayerGainedBlock(blockAmount)` (:42-48): `stopPulse` is render state; the value is
    /// the base's `MathUtils.floor(blockAmount)`.
    fn on_player_gained_block(_g: &mut Game, _i: usize, block: f32) -> f32 {
        jfloor(block) as f32
    }

    /// `onVictory()` (:51-53): `stopPulse`, render state only.
    fn on_victory(_g: &mut Game, _i: usize) {}

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:56-58): the constructor (`new`)
}
