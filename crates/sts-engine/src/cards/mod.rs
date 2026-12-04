//! Java: com/megacrit/cardcrawl/cards/AbstractCard.java (the per-instance fields, :52-114,
//! 261-263) — the card value, the per-combat card arena and the identity counters
//! (DESIGN §2.2). Behaviour lives in [`abstract_card`] (the base methods), [`card_group`]
//! (CardGroup), [`soul_group`] (R-SOUL) and the per-card files under [`red`] and [`status`].

pub mod abstract_card;
pub mod blue;
pub mod card_group;
pub mod card_queue_item;
pub mod colorless;
pub mod curses;
pub mod damage_info;
pub mod green;
pub mod option_cards;
pub mod purple;
pub mod red;
pub mod soul_group;
pub mod status;
pub mod temp_cards;

use std::ops::{Index, IndexMut};

use crate::damage_arrays::MultiDamage;
use crate::generated::cards::CardDef;
use crate::generated::enums::{CardTarget, CardType, DamageType};
use crate::generated::ids::CardId;
use crate::inline_vec::InlineVec;

/// A card object of the current combat: a handle into [`CardArena`], never reused within an
/// episode (the numbering continues across combats), so `CardRef` equality is Java `==` and a
/// handle kept from an earlier combat fails loudly instead of naming a new card.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct CardRef(pub u32);

/// Inline capacity of the card lists an action holds while a hand select is up
/// (`ArmamentsAction.cannotUpgrade`, `DualWieldAction.cannotDuplicate`) and of
/// `ExhumeAction.exhumes`: the hand holds at most `Settings.MAX_HAND_SIZE` = 10 cards
/// (J:core/Settings.java:185), so the select path does not allocate for them (the Exhumes of an
/// exhaust pile with more than ten spill to the heap).
pub const HELD_CARDS_INLINE: usize = 10;

/// The padding of an [`InlineVec`] of card handles, never a card: `u32::MAX` is past every
/// arena, so a read through it panics instead of naming a card. Only [`InlineVec`]'s unused
/// inline slots hold it.
impl Default for CardRef {
    fn default() -> Self {
        CardRef(u32::MAX)
    }
}

/// A card list an action holds, inline up to [`HELD_CARDS_INLINE`] (a `Vec` beyond).
pub type HeldCards = InlineVec<CardRef, HELD_CARDS_INLINE>;

/// The logic fields of one `AbstractCard` object. Static facts (type, rarity, color, tags) are in
/// the generated [`CardDef`]. Field names follow the canonical dump (canonical_state.md §5.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: CardId,
    /// Java object identity: fresh for every new `AbstractCard` object. Never exported.
    pub uid: u32,
    /// Java `uuid`: shared by `makeSameInstanceOf` copies.
    pub uuid: u32,
    pub upgraded: bool,
    pub times_upgraded: i32,
    pub misc: i32,
    pub cost: i32,
    pub cost_for_turn: i32,
    pub is_cost_modified: bool,
    pub is_cost_modified_for_turn: bool,
    pub free_to_play_once: bool,
    pub energy_on_use: i32,
    pub ignore_energy_on_use: bool,
    pub base_damage: i32,
    pub damage: i32,
    pub is_damage_modified: bool,
    pub base_block: i32,
    pub block: i32,
    pub is_block_modified: bool,
    pub base_magic: i32,
    pub magic: i32,
    pub is_magic_modified: bool,
    pub base_heal: i32,
    pub heal: i32,
    pub base_draw: i32,
    pub draw: i32,
    pub base_discard: i32,
    pub discard: i32,
    /// `multiDamage`: `None` while the Java array is null; the elements are in
    /// `Game::damage_arrays` (no allocation per `calculateCardDamage`, whatever the number of
    /// monsters). The card's own array: never shared ([`crate::damage_arrays`]).
    pub multi_damage: Option<MultiDamage>,
    pub is_multi_damage: bool,
    pub damage_type: DamageType,
    pub damage_type_for_turn: DamageType,
    pub target: CardTarget,
    pub exhaust: bool,
    pub exhaust_on_use_once: bool,
    pub exhaust_on_fire: bool,
    pub is_ethereal: bool,
    pub retain: bool,
    pub self_retain: bool,
    pub is_innate: bool,
    pub purge_on_use: bool,
    pub dont_trigger_on_use: bool,
    pub is_in_autoplay: bool,
    pub return_to_hand: bool,
    pub shuffle_back: bool,
    pub in_bottle_flame: bool,
    pub in_bottle_lightning: bool,
    pub in_bottle_tornado: bool,
    // Display-only upgrade markers (`upgradedDamage` ...), read by `displayUpgrades`; kept so
    // the upgrade helpers stay literal. Not dumped.
    pub upgraded_cost: bool,
    pub upgraded_damage: bool,
    pub upgraded_block: bool,
    pub upgraded_magic: bool,
}

impl Card {
    pub fn def(&self) -> &'static CardDef {
        self.id.def()
    }

    /// `type` (static per id).
    pub fn card_type(&self) -> CardType {
        self.def().card_type
    }
}

/// Every card object of the current combat, append-only. Cleared (capacity kept) where Java
/// rebuilds the piles (`AbstractPlayer.preBattlePrep`); the handles of the next combat continue
/// after the last one (`base`), so a stale [`CardRef`] panics on use.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CardArena {
    /// The handle of `slots[0]`: every card of the earlier combats of this episode is below it.
    pub base: u32,
    pub slots: Vec<Card>,
}

crate::clone_fields!(CardArena { base, slots });

impl CardArena {
    pub fn push(&mut self, c: Card) -> CardRef {
        let r = CardRef(self.base + self.slots.len() as u32);
        self.slots.push(c);
        r
    }

    /// Ends the combat's cards: later handles start after the last one.
    pub fn clear(&mut self) {
        self.base += self.slots.len() as u32;
        self.slots.clear();
    }

    /// [`CardArena::clear`], except that the cards `keep` names (distinct handles of this arena)
    /// survive as the next arena's first cards, in `keep`'s order; each `keep[k]` is rewritten to
    /// its card's new handle. Not Java: the relic-held cards that outlive a combat
    /// (`relics::clear_arena_keeping_held_cards`). No allocation: the kept cards are swapped to
    /// the front in place and the rest truncated (capacity kept).
    pub fn clear_keeping(&mut self, keep: &mut [CardRef]) {
        // Where each kept card is now: a swap moves the card at the front slot to the kept
        // card's old slot, so a later kept card that sat there moves with it.
        let mut pos: InlineVec<usize, 4> = InlineVec::new();
        for &r in keep.iter() {
            pos.push(self.slot(r));
        }
        let pos = pos.as_mut_slice();
        for k in 0..keep.len() {
            let s = pos[k];
            debug_assert!(s >= k, "distinct handles");
            self.slots.swap(k, s);
            for p in pos[k + 1..].iter_mut() {
                if *p == k {
                    *p = s;
                }
            }
        }
        self.base += self.slots.len() as u32;
        self.slots.truncate(keep.len());
        for (k, r) in keep.iter_mut().enumerate() {
            *r = CardRef(self.base + k as u32);
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn refs(&self) -> impl Iterator<Item = CardRef> + '_ {
        (self.base..self.base + self.slots.len() as u32).map(CardRef)
    }

    fn slot(&self, r: CardRef) -> usize {
        match r.0.checked_sub(self.base) {
            Some(i) => i as usize,
            None => panic!(
                "stale {r:?}: a card of an earlier combat (arena base {})",
                self.base
            ),
        }
    }
}

impl Index<CardRef> for CardArena {
    type Output = Card;
    fn index(&self, r: CardRef) -> &Card {
        &self.slots[self.slot(r)]
    }
}

impl IndexMut<CardRef> for CardArena {
    fn index_mut(&mut self, r: CardRef) -> &mut Card {
        let i = self.slot(r);
        &mut self.slots[i]
    }
}

/// Deterministic replacements for Java object identity and `UUID.randomUUID()` (DESIGN §5
/// "UUIDs"). Both only ever increase within an episode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IdGen {
    pub next_uid: u32,
    pub next_uuid: u32,
}

impl IdGen {
    pub fn uid(&mut self) -> u32 {
        let v = self.next_uid;
        self.next_uid += 1;
        v
    }

    pub fn uuid(&mut self) -> u32 {
        let v = self.next_uuid;
        self.next_uuid += 1;
        v
    }
}
