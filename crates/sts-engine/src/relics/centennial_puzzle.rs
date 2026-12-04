//! Java: com/megacrit/cardcrawl/relics/CentennialPuzzle.java
//!
//! `usedThisCombat` is a **static** field (:11): one flag for the class, shared by every
//! Centennial Puzzle the player holds. With two copies only the first in relic order ever
//! draws (it sets the flag before the second copy's `wasHPLost` runs), and only the first turns
//! grayscale. The oracle does not dump statics (`Fields.java` reflects instance fields only), so
//! the flag cannot be a declared field: it lives in `g.relic_statics`
//! ([`RelicStatics`](crate::relics::RelicStatics), false at start as the class initialiser),
//! reached through the two accessors below.

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `CentennialPuzzle`.
pub struct CentennialPuzzle;

/// The generated id the class registers under (`RelicId::CentennialPuzzle`).
pub const ID: RelicId = RelicId::CentennialPuzzle;

// `new CentennialPuzzle()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

/// `CentennialPuzzle.usedThisCombat` (the static, :11).
fn used_this_combat(g: &Game) -> bool {
    g.relic_statics.centennial_puzzle_used_this_combat
}

/// `CentennialPuzzle.usedThisCombat = v`.
fn set_used_this_combat(g: &mut Game, v: bool) {
    g.relic_statics.centennial_puzzle_used_this_combat = v;
}

impl RelicClass for CentennialPuzzle {
    /// Everything it creates (DrawCardAction, RelicAboveCreatureAction) is ported; the static
    /// lives in `g.relic_statics` (module docs).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atPreBattle()` (:23-27): clears the static; `pulse`/`beginPulse` are render state.
    fn at_pre_battle(g: &mut Game, _i: usize) {
        set_used_this_combat(g, false);
    }

    /// `wasHPLost(damageAmount)` (:30-39): the first HP loss of the combat (for the class, not
    /// the instance) queues `DrawCardAction(p, 3)` on top, then a RelicAbove placeholder above
    /// it.
    fn was_hp_lost(g: &mut Game, i: usize, d: i32) {
        if d > 0 && g.room.phase == RoomPhase::Combat && !used_this_combat(g) {
            // flash, pulse = false: cosmetic
            let a = DrawCardAction::new(g, Some(Creature::Player), 3, false);
            add_to_top(g, Action::DrawCard(a));
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            set_used_this_combat(g, true);
            g.player.relics[i].grayscale = true;
        }
    }

    /// `justEnteredRoom(room)` (:42-44).
    fn just_entered_room(g: &mut Game, i: usize) {
        g.player.relics[i].grayscale = false;
    }

    /// `onVictory()` (:47-49): `pulse = false`. Only the glow reads this relic's `pulse`
    /// (`Relic::pulse` is written where logic reads it: Slaver's Collar).
    fn on_victory(_g: &mut Game, _i: usize) {}

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:52-54): the constructor (`new`)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:relics/CentennialPuzzle.java:11, 23-39): the flag is a static, so of two
    //! copies only the first in relic order draws and turns grayscale, and a second HP loss in
    //! the same combat draws nothing; `atPreBattle` clears it. Lockstep sees the two-copy case
    //! only when a loadout repeats the relic.

    use super::*;
    use crate::cards::damage_info::DamageInfo;
    use crate::characters::abstract_player;
    use crate::generated::enums::DamageType;
    use crate::generated::ids::EncounterId;
    use crate::relics::RelicStatics;
    use crate::spec::{CombatSpec, RelicEntry, start_combat};
    use crate::trace::TraceOpts;

    fn draws(g: &Game) -> usize {
        g.am.actions
            .iter()
            .filter(|a| matches!(a, Action::DrawCard(_)))
            .count()
    }

    fn lose_hp(g: &mut Game) {
        let mut info = DamageInfo::new(None, 2, DamageType::HpLoss);
        abstract_player::damage(g, &mut info);
    }

    #[test]
    fn two_copies_share_the_flag() {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        for _ in 0..2 {
            spec.relics.push(RelicEntry {
                id: ID,
                counter: None,
                used_up: None,
                grayscale: None,
                card: None,
            });
        }
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        g.am.actions.clear();
        assert_eq!(g.relic_statics, RelicStatics::default());
        lose_hp(&mut g);
        assert_eq!(draws(&g), 1, "the first copy only");
        assert!(g.relic_statics.centennial_puzzle_used_this_combat);
        let gray: Vec<bool> = g.player.relics[1..].iter().map(|r| r.grayscale).collect();
        assert_eq!(gray, [true, false]);
        lose_hp(&mut g);
        assert_eq!(draws(&g), 1, "used this combat");
        <CentennialPuzzle as RelicClass>::at_pre_battle(&mut g, 2);
        assert_eq!(g.relic_statics, RelicStatics::default());
    }
}
