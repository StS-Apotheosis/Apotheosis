//! Java: (none) — what one action does to the master deck, the relics and the max HP, from the
//! public state alone: the game knowledge behind the RL env's `act_deck` table (schema 1.22;
//! docs/research/2026-10-16-option-xattn-design.md §2.1 as amended on 2026-10-16), as
//! [`crate::next_rooms`] is the bags'. Not Java state, and never a roll: an effect drawn on an RNG
//! or hidden at the decision is a [`Change::Random`] atom.
//!
//! The env's tables push an action's atomic effects into an [`Effect`] in the order the game
//! applies them, each an [`Atom`]: a card obtained (through `ShowCardAndObtainEffect` or
//! `FastCardObtainEffect`, so Omamori's charges negate a curse, J:vfx/FastCardObtainEffect.java:
//! 16-23, and every relic's `onObtainCard` runs: the eggs' upgrade, Darkstone Periapt's 6 max HP
//! on a curse as a MAX_HP atom after it, J:vfx/cardManip/ShowCardAndObtainEffect.java:91-104),
//! removed (`masterDeck.removeCard`: Parasite's `onRemoveFromMasterDeck` costs 3 max HP, a MAX_HP
//! atom after it, J:cards/curses/Parasite.java:33-36), upgraded or duplicated; a relic obtained
//! (then its `onEquip`'s atoms: [`crate::relics::deck_effect`]); a max HP change; a random
//! effect; a deck grid that carries the rest of the change.
//!
//! **The env's lone-action chain.** The env applies a decision with one legal action itself
//! (DESIGN §7.3), and masks the useless cancels of the campfire's and the shop's deck grids and of
//! the confirm step. So an action's atoms include what the lone actions after it in the same room
//! do: a deck grid whose candidates are all one card ([`Effect::open_grid`]: its picks and its
//! confirm step apply themselves), a confirmation grid's confirm. They stop at the room's end:
//! what a lone map move into the next room starts is not the action's.

use crate::generated::enums::{CardColor, CardRarity, CardType};
use crate::generated::ids::{CardId, EncounterId, RelicId};

/// One atom's kind, as the `act_deck` table's `change` column codes it (the env's
/// `schema::DeckChange`, code for code). `UpgradeAll` and `Fight` are the amended layout's, kept
/// for the event tables to come; no v1 table makes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Change {
    None = 0,
    AddCard = 1,
    RemoveCard = 2,
    UpgradeCard = 3,
    UpgradeAll = 4,
    DuplicateCard = 5,
    AddRelic = 6,
    MaxHp = 7,
    Fight = 8,
    Random = 9,
    Deferred = 10,
    DeferredRemove = 11,
    DeferredUpgrade = 12,
    DeferredDuplicate = 13,
}

impl Change {
    pub const ALL: [Change; 14] = [
        Change::None,
        Change::AddCard,
        Change::RemoveCard,
        Change::UpgradeCard,
        Change::UpgradeAll,
        Change::DuplicateCard,
        Change::AddRelic,
        Change::MaxHp,
        Change::Fight,
        Change::Random,
        Change::Deferred,
        Change::DeferredRemove,
        Change::DeferredUpgrade,
        Change::DeferredDuplicate,
    ];

    pub fn from_code(c: u8) -> Option<Change> {
        Change::ALL.get(c as usize).copied()
    }
}

/// One atomic effect: one `act_deck` row's content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Atom {
    pub change: Change,
    /// The card added, removed, upgraded or duplicated, and its upgrades after the action.
    pub card: Option<(CardId, i32)>,
    /// The relic obtained.
    pub relic: Option<RelicId>,
    /// A MAX_HP atom's change.
    pub max_hp: i32,
    /// A FIGHT atom's encounter and the probability of that encounter given the action, in
    /// 1/1000 (an action's FIGHT atoms sum to at most 1000, the rest is no fight; no v1 table
    /// makes one).
    pub enc: Option<EncounterId>,
    pub p_permille: i32,
}

impl Atom {
    const fn of(change: Change) -> Atom {
        Atom {
            change,
            card: None,
            relic: None,
            max_hp: 0,
            enc: None,
            p_permille: 0,
        }
    }
}

/// A master-deck card as the player sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeckCard {
    pub id: CardId,
    pub upgrades: i32,
    /// In a Bottled relic (the card's bottle icon).
    pub bottled: bool,
}

/// The public state the tables read: the master deck (any order), the relics as `(relic,
/// counter)` (Omamori's charges are its counter, which its tooltip shows) and the max HP.
#[derive(Clone, Copy, Debug)]
pub struct DeckCtx<'a> {
    pub deck: &'a [DeckCard],
    pub relics: &'a [(RelicId, i32)],
    pub max_hp: i32,
}

impl DeckCtx<'_> {
    pub fn has_relic(&self, id: RelicId) -> bool {
        self.relics.iter().any(|&(r, _)| r == id)
    }

    /// The relic's counter, if held.
    pub fn counter(&self, id: RelicId) -> Option<i32> {
        self.relics.iter().find(|&&(r, _)| r == id).map(|&(_, c)| c)
    }

    /// The deck's cards that `filter` keeps ([`Candidates`]).
    pub fn candidates(&self, filter: impl Fn(&DeckCard) -> bool) -> Candidates {
        let mut c = Candidates::default();
        for d in self.deck {
            if filter(d) {
                c.add(d.id, d.upgrades, 1);
            }
        }
        c
    }
}

/// A multiset of cards as `(card, upgrades)`: how many, and whether they are all one card (so an
/// effect on any of them is one outcome, and a grid over them shows one row).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Candidates {
    pub n: usize,
    /// The first card's key.
    pub key: Option<(CardId, i32)>,
    /// Every card has that key.
    pub same: bool,
}

impl Candidates {
    pub fn add(&mut self, id: CardId, upgrades: i32, count: usize) {
        if count == 0 {
            return;
        }
        match self.key {
            None => {
                self.key = Some((id, upgrades));
                self.same = true;
            }
            Some(k) if k != (id, upgrades) => self.same = false,
            Some(_) => {}
        }
        self.n += count;
    }
}

/// `canUpgrade()` from the public card (J:cards/AbstractCard.java:691-697: a CURSE or STATUS
/// never, any other card while not upgraded; Searing Blow always,
/// J:cards/red/SearingBlow.java:57-59).
pub fn can_upgrade(id: CardId, upgrades: i32) -> bool {
    if id == CardId::SearingBlow {
        return true;
    }
    !matches!(id.def().card_type, CardType::Curse | CardType::Status) && upgrades == 0
}

/// `getPurgeableCards()`'s test (J:cards/CardGroup.java:1037-1047): not Necronomicurse, Curse of
/// the Bell or Ascender's Bane.
pub fn is_purgeable(id: CardId) -> bool {
    !matches!(
        id,
        CardId::Necronomicurse | CardId::CurseOfTheBell | CardId::AscendersBane
    )
}

/// A card of the curse color (`card.color == CURSE`: Omamori's and Darkstone Periapt's test).
pub fn is_curse(id: CardId) -> bool {
    id.def().color == CardColor::Curse
}

/// The deck grids' groups: purgeable (`getPurgeableCards`), purgeable and not bottled (the shop's
/// purge, the campfire's Toke, the events'), upgradable (`getUpgradableCards`, bottled ones
/// included).
pub fn purgeable(d: &DeckCard) -> bool {
    is_purgeable(d.id)
}

pub fn purgeable_unbottled(d: &DeckCard) -> bool {
    is_purgeable(d.id) && !d.bottled
}

pub fn upgradable(d: &DeckCard) -> bool {
    can_upgrade(d.id, d.upgrades)
}

/// What a deck grid's pick does to its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Upgrade,
    Remove,
    /// A stat-equivalent copy obtained.
    Duplicate,
    /// Bonfire Spirits' offering (J:events/shrines/Bonfire.java `setReward`, then the removal): a
    /// curse gives Spirit Poop (a Circlet when held), a rare +10 max HP, the others heal.
    BonfireOffer,
    /// The Designer's full service (J:events/shrines/Designer.java): removed, then a random
    /// upgradable card of the rest upgraded.
    RemoveAndUpgrade,
}

/// The atoms of one action ([`Effect::atoms`]; module docs).
#[derive(Clone, Debug)]
pub struct Effect<'a> {
    ctx: &'a DeckCtx<'a>,
    /// Omamori's charges left (its counter; 0 without it).
    wards: i32,
    /// The max HP after the atoms so far.
    max_hp: i32,
    /// The relics this action gained so far (the first few).
    gained: [Option<RelicId>; 4],
    atoms: [Atom; MAX_ATOMS],
    n: usize,
    /// Atoms past [`MAX_ATOMS`] (dropped).
    pub dropped: usize,
}

/// The most atoms one action holds (a v1 action makes at most four).
pub const MAX_ATOMS: usize = 16;

impl<'a> Effect<'a> {
    pub fn new(ctx: &'a DeckCtx<'a>) -> Effect<'a> {
        Effect {
            ctx,
            wards: ctx.counter(RelicId::Omamori).unwrap_or(0),
            max_hp: ctx.max_hp,
            gained: [None; 4],
            atoms: [Atom::of(Change::None); MAX_ATOMS],
            n: 0,
            dropped: 0,
        }
    }

    pub fn ctx(&self) -> &'a DeckCtx<'a> {
        self.ctx
    }

    /// The atoms, in order.
    pub fn atoms(&self) -> &[Atom] {
        &self.atoms[..self.n]
    }

    fn push(&mut self, a: Atom) {
        if self.n < MAX_ATOMS {
            self.atoms[self.n] = a;
            self.n += 1;
        } else {
            self.dropped += 1;
        }
    }

    /// Whether the relic is held or was gained by this action.
    pub fn holds(&self, id: RelicId) -> bool {
        self.ctx.has_relic(id) || self.gained.contains(&Some(id))
    }

    fn card(&mut self, change: Change, card: CardId, upgrades: i32) {
        self.push(Atom {
            card: Some((card, upgrades)),
            ..Atom::of(change)
        });
    }

    /// The upgrade an egg gives a card it obtains (`onObtainCard`, J:relics/MoltenEgg2.java:37-41,
    /// ToxicEgg2, FrozenEgg2: an ATTACK, SKILL or POWER that `canUpgrade()` and is not upgraded).
    fn egg(&self, card: CardId, upgrades: i32) -> i32 {
        let egg = match card.def().card_type {
            CardType::Attack => RelicId::MoltenEgg2,
            CardType::Skill => RelicId::ToxicEgg2,
            CardType::Power => RelicId::FrozenEgg2,
            _ => return upgrades,
        };
        if upgrades == 0 && can_upgrade(card, upgrades) && self.holds(egg) {
            1
        } else {
            upgrades
        }
    }

    /// Whether Omamori negates a curse obtained now (and spends its charge).
    fn negated(&mut self, card: CardId) -> bool {
        if is_curse(card) && self.wards != 0 && self.holds(RelicId::Omamori) {
            self.wards -= 1;
            return true;
        }
        false
    }

    /// The relics' `onObtainCard` after an obtain: Darkstone Periapt's max HP on a curse.
    fn obtained(&mut self, card: CardId) {
        if is_curse(card) && self.holds(RelicId::DarkstonePeriapt) {
            self.max_hp(6);
        }
    }

    /// A card obtained through an obtain effect.
    pub fn obtain(&mut self, card: CardId, upgrades: i32) {
        if self.negated(card) {
            return;
        }
        let u = self.egg(card, upgrades);
        self.card(Change::AddCard, card, u);
        self.obtained(card);
    }

    /// A stat-equivalent copy of a deck card obtained through an obtain effect.
    pub fn duplicate(&mut self, card: CardId, upgrades: i32) {
        if self.negated(card) {
            return;
        }
        let u = self.egg(card, upgrades);
        self.card(Change::DuplicateCard, card, u);
        self.obtained(card);
    }

    /// A deck card removed (`masterDeck.removeCard`).
    pub fn remove(&mut self, card: CardId, upgrades: i32) {
        self.card(Change::RemoveCard, card, upgrades);
        if card == CardId::Parasite {
            self.max_hp(-3);
        }
    }

    /// A deck card upgraded once (`upgrades` before the upgrade).
    pub fn upgrade(&mut self, card: CardId, upgrades: i32) {
        self.card(Change::UpgradeCard, card, upgrades + 1);
    }

    /// A relic obtained, then its `onEquip`'s atoms. A Circlet while one is held only counts up
    /// (J:rooms/AbstractRoom.java `spawnRelicAndObtain`: `getRelic("Circlet").counter++`).
    pub fn relic(&mut self, id: RelicId) {
        if id == RelicId::Circlet && self.holds(RelicId::Circlet) {
            return;
        }
        if let Some(slot) = self.gained.iter_mut().find(|g| g.is_none()) {
            *slot = Some(id);
        }
        self.push(Atom {
            relic: Some(id),
            ..Atom::of(Change::AddRelic)
        });
        crate::relics::deck_effect::equip(id, self);
    }

    /// A max HP change: `increaseMaxHp(amount)` or `decreaseMaxHealth(-amount)` (which stops at
    /// 1); nothing when it moves nothing.
    pub fn max_hp(&mut self, amount: i32) {
        let m = self.max_hp.wrapping_add(amount);
        let m = if amount < 0 && m <= 1 { 1 } else { m };
        let d = m - self.max_hp;
        self.max_hp = m;
        if d != 0 {
            self.push(Atom {
                max_hp: d,
                ..Atom::of(Change::MaxHp)
            });
        }
    }

    /// A random or hidden effect.
    pub fn random(&mut self) {
        self.push(Atom::of(Change::Random));
    }

    /// One card picked from a deck grid, `pick`'s effect on it.
    pub fn pick(&mut self, pick: Pick, card: CardId, upgrades: i32) {
        match pick {
            Pick::Upgrade => self.upgrade(card, upgrades),
            Pick::Remove => self.remove(card, upgrades),
            Pick::Duplicate => self.duplicate(card, upgrades),
            Pick::BonfireOffer => {
                match card.def().rarity {
                    CardRarity::Curse => self.relic(if self.holds(RelicId::SpiritPoop) {
                        RelicId::Circlet
                    } else {
                        RelicId::SpiritPoop
                    }),
                    CardRarity::Rare => self.max_hp(10),
                    _ => {}
                }
                self.remove(card, upgrades);
            }
            Pick::RemoveAndUpgrade => {
                self.remove(card, upgrades);
                upgrade_one_but(self, (card, upgrades));
            }
        }
    }

    /// A deck grid opened over `cands` for `picks` picks: when it shows one row and has no
    /// cancel, its picks (and confirm step) apply themselves (the env's lone-action chain), so
    /// the atoms are `pick`'s on that card, `picks` copies at most; else a deferred atom. The
    /// three that name the grid's kind (DEFERRED_REMOVE, DEFERRED_UPGRADE, DEFERRED_DUPLICATE)
    /// mean exactly one pick (the table carries no pick count); a grid of more picks (Empty
    /// Cage's two removals), or of another kind, is a plain DEFERRED.
    pub fn open_grid(&mut self, cands: Candidates, picks: usize, cancel: bool, pick: Pick) {
        match cands.key {
            Some((card, u)) if cands.same && !cancel => {
                for _ in 0..picks.min(cands.n) {
                    self.pick(pick, card, u);
                }
            }
            _ if picks > 1 => self.push(Atom::of(Change::Deferred)),
            _ => self.push(Atom::of(match pick {
                Pick::Remove => Change::DeferredRemove,
                Pick::Upgrade => Change::DeferredUpgrade,
                Pick::Duplicate => Change::DeferredDuplicate,
                Pick::BonfireOffer | Pick::RemoveAndUpgrade => Change::Deferred,
            })),
        }
    }

    /// A reward screen or other later choice the action opens whose content is random (Orrery's
    /// and Tiny House's card items, Calling Bell's relics).
    pub fn random_offer(&mut self) {
        self.random();
    }
}

/// One random upgradable card of the deck less one copy of `gone` upgraded (the Designer's full
/// service, after its removal: the rest shuffled, the first upgraded).
fn upgrade_one_but(e: &mut Effect<'_>, gone: (CardId, i32)) {
    let mut skipped = false;
    let mut c = Candidates::default();
    for d in e.ctx().deck {
        if !skipped && (d.id, d.upgrades) == gone {
            skipped = true;
            continue;
        }
        if upgradable(d) {
            c.add(d.id, d.upgrades, 1);
        }
    }
    match c.key {
        None => {}
        Some((id, u)) if c.same => e.upgrade(id, u),
        Some(_) => e.random(),
    }
}

/// `k` cards upgraded among the deck cards `filter` keeps, chosen by a shuffle (Whetstone, War
/// Paint, Tiny House): every candidate when there are at most `k` of them, `k` copies when they
/// are all one card, else random.
pub fn upgrade_some(e: &mut Effect<'_>, k: usize, filter: impl Fn(&DeckCard) -> bool) {
    let ctx = e.ctx();
    let c = ctx.candidates(&filter);
    if c.n == 0 {
        return;
    }
    if c.n <= k {
        for d in ctx.deck {
            if filter(d) {
                e.upgrade(d.id, d.upgrades);
            }
        }
    } else if c.same {
        let (id, u) = c.key.expect("a candidate");
        for _ in 0..k {
            e.upgrade(id, u);
        }
    } else {
        e.random();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: CardId, upgrades: i32) -> DeckCard {
        DeckCard {
            id,
            upgrades,
            bottled: false,
        }
    }

    fn ctx<'a>(deck: &'a [DeckCard], relics: &'a [(RelicId, i32)]) -> DeckCtx<'a> {
        DeckCtx {
            deck,
            relics,
            max_hp: 80,
        }
    }

    fn changes(e: &Effect<'_>) -> Vec<Change> {
        e.atoms().iter().map(|a| a.change).collect()
    }

    #[test]
    fn obtains_follow_the_curse_ward_the_eggs_and_darkstone() {
        let deck = [card(CardId::StrikeR, 0)];
        let relics = [
            (RelicId::Omamori, 1),
            (RelicId::MoltenEgg2, -1),
            (RelicId::DarkstonePeriapt, -1),
        ];
        let c = ctx(&deck, &relics);
        // One charge: the first curse is negated, the second obtained with Darkstone's 6.
        let mut e = Effect::new(&c);
        e.obtain(CardId::Regret, 0);
        assert!(e.atoms().is_empty());
        e.obtain(CardId::Regret, 0);
        assert_eq!(changes(&e), [Change::AddCard, Change::MaxHp]);
        assert_eq!(
            (e.atoms()[0].card, e.atoms()[1].max_hp),
            (Some((CardId::Regret, 0)), 6)
        );
        // The egg upgrades an unupgraded attack, not a skill.
        let mut e = Effect::new(&c);
        e.obtain(CardId::Anger, 0);
        e.obtain(CardId::Armaments, 0);
        assert_eq!(e.atoms()[0].card, Some((CardId::Anger, 1)));
        assert_eq!(e.atoms()[1].card, Some((CardId::Armaments, 0)));
    }

    #[test]
    fn atoms_follow_the_parts() {
        let deck = [card(CardId::StrikeR, 0), card(CardId::Parasite, 0)];
        let c = ctx(&deck, &[]);
        let mut e = Effect::new(&c);
        e.remove(CardId::Parasite, 0);
        assert_eq!(changes(&e), [Change::RemoveCard, Change::MaxHp]);
        assert_eq!(e.atoms()[1].max_hp, -3);
        let mut e = Effect::new(&c);
        e.max_hp(-200);
        assert_eq!(e.atoms()[0].max_hp, -79);
        // A grid of one row and no cancel applies itself; two rows wait for the pick.
        let mut e = Effect::new(&c);
        e.open_grid(c.candidates(upgradable), 1, false, Pick::Upgrade);
        assert_eq!(e.atoms()[0].card, Some((CardId::StrikeR, 1)));
        let mut e = Effect::new(&c);
        e.open_grid(c.candidates(purgeable), 1, false, Pick::Remove);
        assert_eq!(changes(&e), [Change::DeferredRemove]);
        let mut e = Effect::new(&c);
        e.open_grid(c.candidates(upgradable), 1, true, Pick::Upgrade);
        assert_eq!(changes(&e), [Change::DeferredUpgrade]);
        // A grid of two picks is a plain DEFERRED (the named kinds mean one pick).
        let mut e = Effect::new(&c);
        e.open_grid(c.candidates(purgeable), 2, false, Pick::Remove);
        assert_eq!(changes(&e), [Change::Deferred]);
        // Mango: the relic, then its max HP.
        let mut e = Effect::new(&c);
        e.relic(RelicId::Mango);
        assert_eq!(changes(&e), [Change::AddRelic, Change::MaxHp]);
        assert_eq!(e.atoms()[1].max_hp, 14);
    }

    #[test]
    fn upgrades_follow_can_upgrade() {
        assert!(can_upgrade(CardId::StrikeR, 0) && !can_upgrade(CardId::StrikeR, 1));
        assert!(can_upgrade(CardId::SearingBlow, 3));
        assert!(!can_upgrade(CardId::Regret, 0) && !can_upgrade(CardId::Wound, 0));
        assert!(!is_purgeable(CardId::AscendersBane) && is_purgeable(CardId::Regret));
        assert_eq!(Change::from_code(10), Some(Change::Deferred));
        assert_eq!(Change::from_code(13), Some(Change::DeferredDuplicate));
        assert_eq!(Change::from_code(14), None);
    }
}
