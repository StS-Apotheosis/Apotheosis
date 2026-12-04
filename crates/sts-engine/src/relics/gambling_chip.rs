//! Java: com/megacrit/cardcrawl/relics/GamblingChip.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::gambling_chip_action::GamblingChipAction;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};

/// `GamblingChip`.
pub struct GamblingChip;

/// The generated id the class registers under (`RelicId::GamblingChip`).
pub const ID: RelicId = RelicId::GamblingChip;

crate::java_fields! {
    /// J:relics/GamblingChip.java:9
    pub struct Fields {
        activated: bool = "activated",
    }
}

// `new GamblingChip()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for GamblingChip {
    /// Ported in full (M2, T3).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers: `activated = false` (:9).
    fn new_data() -> RelicData {
        RelicData::GamblingChip(Fields { activated: false })
    }

    /// `atBattleStartPreDraw()` (:21-23).
    fn at_battle_start_pre_draw(g: &mut Game, i: usize) {
        Self::f_mut(g, i).activated = false;
    }

    /// `atTurnStartPostDraw()` (:26-33): once per combat, the discard-and-draw hand select.
    fn at_turn_start_post_draw(g: &mut Game, i: usize) {
        if !Self::f(g, i).activated {
            Self::f_mut(g, i).activated = true;
            // flash(): display
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let a = GamblingChipAction::new(Some(Creature::Player), false);
            add_to_bottom(g, Action::GamblingChip(a));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:36-38): the constructor (`new`)
}
