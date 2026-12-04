//! Java: com/megacrit/cardcrawl/cards/curses/Parasite.java — `use` and `upgrade` are empty
//! (:29-30, :39-40); the constructor's values (cost -2, CURSE, NONE) come from the jar dump
//! (`CardDef`). It is unplayable (`AbstractCard.canUse`: a curse below cost -1 without Blue
//! Candle) and has no combat hook.

use crate::cards::abstract_card::CardClass;
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Parasite`.
pub struct Parasite;

/// The generated id the class registers under (`CardId::Parasite`).
pub const ID: CardId = CardId::Parasite;

// `new Parasite()` (:14-26): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Parasite {
    /// Nothing to create.
    const PORTED: bool = true;

    /// `use(p, m)` (:29-30): empty.
    fn use_(_g: &mut Game, _c: CardRef, _m: Option<MonRef>) {}

    /// `upgrade()` (:39-40): empty.
    fn upgrade(_card: &mut Card) {}

    /// `onRemoveFromMasterDeck()` (:33-36): removing it from the master deck costs 3 max HP
    /// (`decreaseMaxHealth(3)`); the sound is cosmetic.
    fn on_remove_from_master_deck(g: &mut Game, _card: &Card) {
        crate::creature::decrease_max_health(g, crate::creature::Creature::Player, 3);
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
