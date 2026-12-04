//! Java: com/megacrit/cardcrawl/monsters/exordium/ApologySlime.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterClass};

/// `ApologySlime`.
pub struct ApologySlime;

/// The generated id the class registers under (`MonsterId::ApologySlime`).
pub const ID: MonsterId = MonsterId::ApologySlime;

/// `TACKLE` (:28).
pub const TACKLE: i8 = 1;
/// `DEBUFF` (:29).
pub const DEBUFF: i8 = 2;

/// `new ApologySlime()` (:31-38).
pub fn new(_g: &mut Game) -> MonRef {
    todo!("M2 ApologySlime.<init>")
}

impl MonsterClass for ApologySlime {
    /// Not ported yet: a stub the scaffold wrote.
    const PORTED: bool = false;
    type Fields = NoFields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("TACKLE", TACKLE), ("DEBUFF", DEBUFF)];

    /// The A0 `getMove` leaves, in source order (the names behind `cov_leaf!`).
    const AI_LEAVES: &'static [&'static str] = &[];

    /// `usePreBattleAction()` (:41-43).
    fn use_pre_battle_action(_g: &mut Game, _m: MonRef) {
        todo!("M2 ApologySlime.usePreBattleAction")
    }

    /// `takeTurn()` (:46-59).
    fn take_turn(_g: &mut Game, _m: MonRef) {
        todo!("M2 ApologySlime.takeTurn")
    }

    /// `getMove(num)` (:62-68).
    fn get_move(_g: &mut Game, _m: MonRef, _num: i32) {
        todo!("M2 ApologySlime.getMove")
    }
}
