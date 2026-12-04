//! Java: com/megacrit/cardcrawl/cards/status/Slimed.java — `use` and `upgrade` are empty
//! (:28-34); the constructor's values (cost 1, STATUS, COLORLESS, SELF, `exhaust = true`) come
//! from the jar dump (`CardDef`). Playing it exhausts it through `UseCardAction`.

use crate::cards::abstract_card::CardClass;
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Slimed`.
pub struct Slimed;

/// The generated id the class registers under (`CardId::Slimed`).
pub const ID: CardId = CardId::Slimed;

impl CardClass for Slimed {
    /// Its paths (exhaust on use through `UseCardAction` and `ExhaustCardEffect`, creation through
    /// `MakeTempCardInDiscardAction` and `ShowCardAndAddToDiscardEffect`) are ported (track TB).
    const PORTED: bool = true;

    /// `use(p, m)` (:28-30): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `upgrade()` (:32-34): empty.
    fn upgrade(_card: &mut Card) {}
}
