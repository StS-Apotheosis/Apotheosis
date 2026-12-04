//! The refreshed card values (schema 2.0, the stale-values fix: the user's decision of
//! 2026-11-23, "correct in place"; `/home/port/mc/reports/stale-card-values.md`).
//!
//! Java caches a card's numbers in its fields (`baseDamage`, `damage`, `baseBlock`, `block`,
//! `magicNumber`) and rewrites them only in `applyPowers`, which reaches a card only through
//! `hand.applyPowers()` (J:cards/CardGroup.java:170-174), and `calculateCardDamage`. The cache can
//! lag the state: a held Body Slam keeps the block of its last refresh (its `applyPowers` writes
//! `baseDamage = currentBlock`, J:cards/red/BodySlam.java), the turn end's `resetAttributes`
//! (J:rooms/AbstractRoom.java:419-429) leaves a retained hand unpowered until the next refresh,
//! and a select opened during a card's play is shown before the play's refresh (Spirit Shield
//! counts the played card). The engine keeps the jar's cached fields (lockstep, the canonical
//! dump); the env's **view** shows, for the cards in hand, the values the card's own
//! `applyPowers` gives now: what the card's face shows once the game refreshes it, and what the
//! real game's hover shows (J:characters/AbstractPlayer.java:2029-2061 runs
//! `calculateCardDamage` then `applyPowers` on the hovered card every frame).
//!
//! **Hand only** (the orchestrator's answer to Q1, 2026-11-23, a narrowing of the user's "hand
//! and limbo"): a card in play (LIMBO: `limbo`, `cardInUse`) keeps its fields. They are what its
//! play computed against its target, `useCard`'s `c.calculateCardDamage(monster)`
//! (J:characters/AbstractPlayer.java:1556), which is what the screen shows while the card is
//! played; an untargeted refresh would show less of the truth there (Headbutt at its own grid
//! select: 30 against a Vulnerable monster, 20 refreshed).
//!
//! **The piles: the state writers' fields only** (`mc/pile-values`, the narrow proposal for the
//! O12 check's class F2, `/home/port/mc/reports/o12-newchars.md`). Java refreshes a pile card only
//! in a few actions (Apotheosis, below; Gash's Claws, J:actions/defect/GashAction.java:21-33):
//! otherwise it keeps the values of its last stay in the hand (or its play's
//! `calculateCardDamage`, or after a turn end's `resetAttributes` its base fields). For most cards
//! that is harmless on a pile row (the featurizer reads a pile row's `base_damage`, `base_block`
//! and `magic`, which for most cards only direct writes change: an upgrade, Claw's or Rampage's
//! growth), but a class whose `applyPowers` writes one of those three from the game's
//! state keeps a number the state has left behind: a draw-pile Mind Blast after Reboot showed 31
//! where its own `applyPowers` gives 29. So on the draw, discard and exhaust piles' rows (the
//! known draw rows included) **those classes' written field, and no other column or card**, is
//! the refresh's ([`pile_field`], [`pile_shown`]): what the card's own `applyPowers` computes
//! where it lies, as the game itself does when it refreshes a pile card (Apotheosis runs
//! `applyPowers` on every upgradable card of the draw, discard and exhaust piles,
//! J:actions/unique/ApotheosisAction.java:17-37). A draw-pile Mind Blast therefore counts itself
//! and a discard-pile Stack too, one more than either would show in the hand; and Body Slam's
//! block can have changed by its next draw. It is not "the number it shows when next drawn" (the
//! alternative, "as if in the hand now", is the user's call). The table, with the Java (every
//! `applyPowers` override among the cards, J:cards/**; the others write `rawDescription` only,
//! FTL, Finisher, Flechettes and Normality, or nothing, Wish):
//!
//! | Class | Field the row takes | Written by its `applyPowers` from |
//! |---|---|---|
//! | Body Slam | `base_damage` | `currentBlock` (J:cards/red/BodySlam.java:42-44) |
//! | Mind Blast | `base_damage` | `drawPile.size()` (J:cards/colorless/MindBlast.java:44-46) |
//! | Blizzard | `base_damage` | Frost channeled × `magicNumber`, when any (J:cards/blue/Blizzard.java:61-72) |
//! | Stack | `base_block` | `discardPile.size()`, +3 upgraded (J:cards/blue/Stack.java:43-49) |
//! | Spirit Shield | `base_block` | other hand cards × `magicNumber` (J:cards/purple/SpiritShield.java:38-48) |
//! | Genetic Algorithm | `base_block` | `misc` (J:cards/blue/GeneticAlgorithm.java:41-43) |
//! | Halt | `magic` | its Wrath block (J:cards/purple/Halt.java:41-48) |
//!
//! Not taken: Ritual Dagger's `base_block` (`baseBlock = misc`, J:cards/colorless/RitualDagger.
//! java:40-42, on an attack whose face shows no block and whose `B` the featurizer does not read:
//! a never-drawn copy shows -1, a drawn one its `misc`; the pile rows keep the cache, the hand
//! the refresh); as in the hand, Thunder Strike's `magic` (J:cards/blue/ThunderStrike.java:53-62
//! writes `baseMagicNumber`, no column, and `magicNumber = 0`, which the face does not show), and
//! the classes whose `applyPowers` restores its base (Brilliance, J:cards/purple/Brilliance.java:
//! 35-41, Perfected Strike, J:cards/red/PerfectedStrike.java:78-83, Heavy Blade, J:cards/red/
//! HeavyBlade.java:47-56: `damage` alone moves, which a pile row's reader does not read). A pile
//! row's `damage` and `block` keep the cache (stale by the spec there, §4 "Live values"). The
//! piles' groups are the shown rows' (two copies whose written field differed only in the cache
//! become one group).
//!
//! [`refresh`] computes them on `&mut Game` as `hand_dmg` computes the hover: each card saved,
//! its class's `applyPowers` dispatch run (`abstract_card::apply_powers`), the five fields read,
//! the card restored, the multi-damage arrays the calls built dropped; debug builds check the
//! restore with the `hand_dmg` guard ([`super::guard`]). One card at a time on the live game
//! equals Java's `hand.applyPowers()` on a copy: no class's `applyPowers` reads another card's
//! cached numbers (the analysis asserted it at every hand card of 31,797 decisions).
//!
//! Which fields the view takes from the refresh ([`shown`]): `damage` and `block` of every card
//! (route R1 hits every card), and `base_damage`, `base_block` and `magic` as the refresh leaves
//! them, which is the cached value for every class whose `applyPowers` does not write them; the
//! classes that do, and what the face shows (`AbstractCard.getDynamicValue`, J:cards/
//! AbstractCard.java:1998-2034: `!D!` is `damage` when `isDamageModified`, else `baseDamage`;
//! `!B!` likewise; `!M!` is `magicNumber` when `isMagicNumberModified`, else
//! `baseMagicNumber`):
//! - Body Slam `baseDamage = currentBlock`, Mind Blast `baseDamage = drawPile.size()`, Blizzard
//!   `baseDamage = Frost channeled × magicNumber` (when any), Stack `baseBlock =
//!   discardPile.size()` (+3 upgraded), Spirit Shield `baseBlock = other hand cards ×
//!   magicNumber`, Genetic Algorithm and Ritual Dagger `baseBlock = misc` (idempotent in a real
//!   game): the face's number is the refreshed base or the damage or block computed from it.
//!   Taken.
//! - Halt (J:cards/purple/Halt.java:41-49): `magicNumber = block` of the Wrath base and
//!   `isMagicNumberModified = isBlockModified`, so the face's `!M!` is the refreshed
//!   `magicNumber` (when not modified the two are equal). Taken.
//! - Thunder Strike (J:cards/blue/ThunderStrike.java:52-68): the refresh sets `baseMagicNumber`
//!   to the Lightning channeled and `magicNumber` to 0, never `isMagicNumberModified`, so the face
//!   shows `baseMagicNumber` (the count), not the refreshed `magicNumber`: **its `magic` stays the
//!   cached value** (the user: "not in it: Thunder Strike's and Halt's magic beyond what the
//!   refresh gives"; the count is public as `scalars.lightning_channeled`).
//! - Brilliance (J:cards/purple/Brilliance.java:35-42): `damage` with the Mantra gained; its
//!   `baseDamage` is restored and `magicNumber` never written: `damage` taken, the rest unchanged.
//! - Perfected Strike and Heavy Blade restore their `baseDamage`: `damage` taken.
//!
//! **Public inputs only:** a class's `applyPowers` reads the player's block, powers, relics and
//! stance, the hand, the draw and discard piles' sizes, Perfected Strike the piles' multisets of
//! Strikes, and the channel and Mantra counters (`scalars` 63-65); never an order, an RNG or an
//! unrevealed card (`perturb_hidden`'s non-interference tests cover every byte).

use sts_engine::Game;
use sts_engine::cards::{Card, CardRef, abstract_card};
use sts_engine::generated::ids::CardId;

/// A card's `[base_damage, damage, base_block, block, magic]` as the view shows them.
pub type Vals = [i32; 5];

/// The refreshed values of the combat card objects the view shows refreshed: the hand's in the
/// order of the view's own iteration ([`super::view::PublicView::hand`]), and the three piles' in
/// pile order ([`Self::pile`]; the state writers' field refreshed, the rest the cache). Empty lists (out of combat, at a terminal row): the view shows
/// the cached fields. Per observation; the buffers are reserved once (a hand holds at most
/// `Settings.MAX_HAND_SIZE` = 10 cards; the piles' list grows with the largest deck, as the
/// arenas do).
#[derive(Clone, Debug)]
pub struct Refreshed {
    pub hand: Vec<Vals>,
    /// The draw, discard and exhaust piles' cards as their rows show them ([`pile_shown`]), in
    /// this order, each in its pile's order; `ends` the end of each pile's part.
    piles: Vec<Vals>,
    ends: [usize; 3],
}

impl Default for Refreshed {
    fn default() -> Self {
        Refreshed {
            hand: Vec::with_capacity(RESERVE),
            piles: Vec::with_capacity(PILES_RESERVE),
            ends: [0; 3],
        }
    }
}

/// The capacity the hand's list is made with.
const RESERVE: usize = 16;
/// The piles' list's first capacity (a starter deck and what a fight adds).
const PILES_RESERVE: usize = 64;

impl Refreshed {
    pub fn clear(&mut self) {
        self.hand.clear();
        self.piles.clear();
        self.ends = [0; 3];
    }

    /// The shown values of pile `k` (0 draw, 1 discard, 2 exhaust), in its pile's order; empty
    /// when none were computed.
    pub fn pile(&self, k: usize) -> &[Vals] {
        let start = if k == 0 { 0 } else { self.ends[k - 1] };
        &self.piles[start..self.ends[k]]
    }
}

/// The cached fields of a card.
pub fn cached(c: &Card) -> Vals {
    [c.base_damage, c.damage, c.base_block, c.block, c.magic]
}

/// What the view shows of a card whose cached fields are `old` and whose refreshed copy is
/// `new` (module docs): the refreshed fields, but Thunder Strike's `magic` the cached one.
pub fn shown(old: &Card, new: &Card) -> Vals {
    let mut v = cached(new);
    if old.id == CardId::ThunderStrike {
        v[4] = old.magic;
    }
    v
}

/// The column a pile row takes from the class's `applyPowers` (module docs' table: 0
/// `base_damage`, 2 `base_block`, 4 `magic` in [`Vals`]); `None`: the row is the cache.
pub fn pile_field(id: CardId) -> Option<usize> {
    match id {
        CardId::BodySlam | CardId::MindBlast | CardId::Blizzard => Some(0),
        CardId::Stack | CardId::SpiritShield | CardId::GeneticAlgorithm => Some(2),
        CardId::Halt => Some(4),
        _ => None,
    }
}

/// What a pile row shows of a card whose cached fields are `old` and whose refreshed copy is
/// `new`: the cache, but the field its class's `applyPowers` writes from the state
/// ([`pile_field`]) the refresh's.
pub fn pile_shown(old: &Card, new: &Card) -> Vals {
    let mut v = cached(old);
    if let Some(k) = pile_field(old.id) {
        v[k] = cached(new)[k];
    }
    v
}

/// `applyPowers` on card `c` of the live game, then the card restored (the multi-damage arrays
/// the call builds are the caller's to drop: [`refresh`] truncates once at the end). Returns the
/// refreshed copy.
pub fn refreshed_card(g: &mut Game, c: CardRef) -> Card {
    let saved = g.cards[c].clone();
    // The call writes a new array, never the card's own (which the restore keeps).
    g.cards[c].multi_damage = None;
    abstract_card::apply_powers(g, c);
    std::mem::replace(&mut g.cards[c], saved)
}

/// Fills `out` with the refreshed values of the hand (in hand order) and the shown values of the
/// draw, discard and exhaust piles (in pile order: [`pile_shown`]). The cards in play keep their
/// fields (module docs). The game is left as found.
pub fn refresh(g: &mut Game, out: &mut Refreshed) {
    out.clear();
    let mark = g.damage_arrays.mark();
    for i in 0..g.player.hand.len() {
        let c = g.player.hand[i];
        let new = refreshed_card(g, c);
        out.hand.push(shown(&g.cards[c], &new));
    }
    // The piles: the state writers' field refreshed where the card lies, as Apotheosis refreshes
    // a pile card (module docs); every other card's row is its cache.
    for k in 0..3 {
        let n = [&g.player.draw, &g.player.discard, &g.player.exhaust][k].len();
        for i in 0..n {
            let c = [&g.player.draw, &g.player.discard, &g.player.exhaust][k][i];
            let v = if pile_field(g.cards[c].id).is_some() {
                let new = refreshed_card(g, c);
                pile_shown(&g.cards[c], &new)
            } else {
                cached(&g.cards[c])
            };
            out.piles.push(v);
        }
        out.ends[k] = out.piles.len();
    }
    g.damage_arrays.truncate(mark);
}
