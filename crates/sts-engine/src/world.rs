//! Java: (none) — the world-dependence signature of a game, for a search over determinized
//! copies of one root (`crate::determinize`; docs/research/2026-11-11-one-world-phase-a.md, the
//! user's design "one world for world-independent lines"). **Not Java state:** game logic never
//! reads [`WorldMarks`]; it is never dumped, compared, exported in an observation or hashed by
//! the determinism set. A search reads [`world_sig`] of a determinized root and of a line played
//! from it: when the two are equal, the line read nothing the determinizer resamples, so the
//! same line from every other determinization of that root is byte for byte the same.
//!
//! **What a world is.** [`crate::determinize::determinize`] replaces, per determinization seed,
//! exactly this (its module docs): `Game::seed` and every RNG stream's state; the encounter
//! lists' hidden tails and the boss list past its public part; the five relic pools' order (and
//! the keys in `DetRecords::rejected`); a closed chest's pre-roll; a shop's stock before its
//! screen showed it; the colorless pool's order; the private pre-rolled state of the events whose
//! class has a hook ([`crate::events::EventClass::HIDDEN_PREROLL`]: fields, and the monsters some
//! build before their fight); a combat event's pre-drawn reward relics and gold; Colosseum's
//! hidden potion roll (`know.potion_roll`, its part of `blizzardPotionMod`); the hidden card
//! rarities' part of `cardBlizzRandomizer` (the counter itself while `know.card_roll` holds a
//! record); in combat the order of the draw pile's unknown positions, and under Runic Dome the
//! current move of each monster the player's belief leaves open (`crate::move_dist`'s
//! `P(now)` with more than one outcome: the move, the history's last entry and the intent's
//! copies, sampled per world), and with or without it the base damage a monster rolled at
//! construction while the player has not seen it (a Louse's bite, a Darkling's Nip:
//! `crate::determinize::unseen_roll`), and the random target of an autoplay that waits behind a
//! select (`crate::determinize::waiting_targets`; its reader is the play itself, a pass in a
//! fight). Everything else is the same in every world.
//!
//! **The signature** has two halves, either of which changing says "this line may depend on the
//! world":
//! - a **digest** of the resampled state itself ([`world_detail`]'s first [`WORLD_DIGESTS`]
//!   columns): every stream's generator state and counter, the seed, and each structure above
//!   that a digest can name (the events' private fields are the exception: marks alone). A draw
//!   advances a stream, a re-creation from the seed replaces it, a pool pop shortens a pool, a
//!   list pop moves a list: every *consuming* read changes the digest whether or not anyone
//!   remembered to mark it.
//! - a **monotone counter of marks** ([`WorldMarks`], one count per [`WorldRead`]): bumped at
//!   every site that reads resampled state, the reads that consume nothing included (a peek at a
//!   list's head, a chest's pre-roll read when it opens, a stock shown, the seed read to create a
//!   stream) and conservatively at every pass of the engine while the room is in COMBAT (any
//!   action may read the draw pile) or holds an event with private pre-rolled state, and at a
//!   step of a game the engine has stopped (`Game::error`: a regeneration that fails stops one
//!   world's game alone).
//!
//! **A sampled move's readers** ([`WorldRead::MonsterMove`], [`mark_move_read`]). Under Runic
//! Dome the observation shows no intent (its one read of an intent there, `gold_at_risk`'s
//! `intent == ESCAPE`, is of a move that is certain in every belief: a thief's ESCAPE follows
//! its Smoke Bomb); game logic reads a monster's current move at these sites, each
//! marked while the move is one the determinizer samples
//! ([`crate::determinize::samples_move`]: a public test, the same in every world): the
//! dispatcher of `takeTurn` (`monsters::take_turn`: every class switches on `nextMove`; the
//! action manager's read of `intent` for the move's name sits right before it), a roll that
//! replaces a move never executed (`abstract_monster::roll_move`: the script's `lastMove` reads
//! the history's last entry; Writhing Mass's Reactive), the three cards that read the target's
//! intent (Spot Weakness, Go for the Eyes, Fear No Evil), `GainBlockRandomMonsterAction` (the
//! Shield Gremlin's: the other monsters' `intent != ESCAPE`), the large slimes' split trigger
//! and Darkling's `damage` (`nextMove != SPLIT`, `!= COUNT`). One read is left unmarked:
//! `AbstractMonster.applyPowers` recomputes `intentDmg` from the move's base damage, a field of
//! the sampled intent itself that no game logic reads (`takeTurn` reads the `damage` list). A
//! test scans the sources for the fields' names (`tests/it/dome_worlds.rs`). In a fight every
//! pass is marked anyway ([`WorldRead::Combat`]); this mark says which lines passed a monster's
//! turn, and it is where the free-kill guard notes a hidden read (`crate::free_kill`).
//!
//! **An unseen rolled amount's readers** ([`WorldRead::RolledDamage`], [`mark_roll_read`]).
//! The base damage a Louse or a Darkling rolled at construction sits in the class's field, in
//! one entry of the monster's `damage` list and in every move of that attack the script set;
//! until the player has seen it (`monsters::MonsterKnow::rolled_seen`) a world holds a value
//! drawn again. Two places make it count, each marked while it is unseen: the dispatcher of
//! `takeTurn` when the executed move is that attack (the `DamageAction` it queues reads the
//! entry's `output`: the hit; a hidden read for the free-kill guard too), and the intent's
//! number computed while intents are drawn (`abstract_monster::rolled_shown`, from
//! `createIntent` and `applyPowers`: the number goes on screen, which changes what a line
//! shows and nothing a play does, so it is a mark and no hidden read, as a re-picked intent).
//! The copies are not reads: a script's `setMove` with the entry's base, `applyPowers`'
//! recomputation of the entry's `output`, and under Runic Dome `createIntent`'s number, which
//! nothing shows. No file but the class's own names the field (a test scans the sources,
//! `tests/it/determinize.rs`), so the class's script and turn are the amount's only readers.
//!
//! The marks never decrease in play and are copied by `clone`; the determinizer puts them back
//! as it found them (its regeneration runs the game's own generators, whose draws and pops are
//! not a line's reads) while it changes the digest, so a root's signature is taken *after* its
//! determinization.
//!
//! **Cost.** A mark is one add on a field of the game. The digest is computed only when a search
//! asks ([`world_sig`]: a few hundred multiply-xor steps), never in a step.

use crate::Game;
use crate::generated::enums::RoomPhase;
use crate::rewards::chests::ChestKind;
use crate::rewards::reward_item::HiddenDraw;
use crate::rng::{Stream, StsRandom};
use crate::rooms::RoomClass;

/// A kind of read of resampled state (module docs), a column of [`WorldMarks`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum WorldRead {
    /// A draw on a stream or on a local generator built from one (`crate::draw`'s functions, all
    /// of them: also a draw with one possible outcome, which still advances the stream),
    /// `setCounter`, the map generator's raw draws.
    Draw,
    /// `Game::seed` read: a stream created from it (the per-floor reseed, an act's `mapRng`,
    /// `NeowEvent.rng`, the `eventRng` duplicates).
    Seed,
    /// `monsterList` or `eliteMonsterList` read or changed: the head a room takes, a pop, a
    /// generation (which reads the entries before).
    EncounterList,
    /// `bossList` read or changed: the head made `bossKey`, a boss room's removal, a shuffle.
    BossList,
    /// A relic pool popped or its emptiness read (`returnRandomRelicKey`,
    /// `returnEndRandomRelicKey`), a pool rebuilt.
    RelicPool,
    /// A closed chest's pre-roll read: the chest opened.
    Chest,
    /// A shop's stock shown for the first time.
    ShopStock,
    /// A pass of the engine while the room holds an event whose class pre-rolls private state the
    /// determinizer resamples ([`crate::events::EventClass::HIDDEN_PREROLL`]).
    Event,
    /// `blizzardPotionMod` read while it carries a hidden roll's part (`know.potion_roll`).
    PotionRoll,
    /// `cardBlizzRandomizer` read while it carries hidden card rarities' part
    /// (`know.card_roll`): a rarity roll, a hidden draw's start.
    CardRoll,
    /// The colorless pool's order read (`returnColorlessCard`).
    Colorless,
    /// A combat event's pre-drawn rewards shown (the reward screen's setup clears
    /// `RewardItem::hidden`).
    HiddenReward,
    /// A pass of the engine that began or ended with the room in COMBAT: any action may read the
    /// draw pile's order.
    Combat,
    /// A monster's current move read while it is one the determinizer samples (Runic Dome, a
    /// belief of more than one outcome, the move not yet executed; module docs).
    MonsterMove,
    /// A base damage rolled at a monster's construction read while the player has not seen it
    /// (the attack's hit, its intent's number put on screen; module docs).
    RolledDamage,
    /// A step of a game whose `error` is set (`settle` returns it before any pass): the episode
    /// the engine stopped. A determinization's own regeneration can stop one world's game (a
    /// list's roll that fails under a content mask), which no other world's line then shares.
    Error,
}

/// The kinds of read ([`WorldRead`]'s variants).
pub const WORLD_READS: usize = 16;

impl WorldRead {
    pub const ALL: [WorldRead; WORLD_READS] = [
        WorldRead::Draw,
        WorldRead::Seed,
        WorldRead::EncounterList,
        WorldRead::BossList,
        WorldRead::RelicPool,
        WorldRead::Chest,
        WorldRead::ShopStock,
        WorldRead::Event,
        WorldRead::PotionRoll,
        WorldRead::CardRoll,
        WorldRead::Colorless,
        WorldRead::HiddenReward,
        WorldRead::Combat,
        WorldRead::MonsterMove,
        WorldRead::RolledDamage,
        WorldRead::Error,
    ];

    /// The column's name in [`WORLD_DETAIL_NAMES`].
    pub const fn name(self) -> &'static str {
        match self {
            WorldRead::Draw => "mark_draw",
            WorldRead::Seed => "mark_seed",
            WorldRead::EncounterList => "mark_encounter_list",
            WorldRead::BossList => "mark_boss_list",
            WorldRead::RelicPool => "mark_relic_pool",
            WorldRead::Chest => "mark_chest",
            WorldRead::ShopStock => "mark_shop_stock",
            WorldRead::Event => "mark_event",
            WorldRead::PotionRoll => "mark_potion_roll",
            WorldRead::CardRoll => "mark_card_roll",
            WorldRead::Colorless => "mark_colorless",
            WorldRead::HiddenReward => "mark_hidden_reward",
            WorldRead::Combat => "mark_combat",
            WorldRead::MonsterMove => "mark_monster_move",
            WorldRead::RolledDamage => "mark_rolled_damage",
            WorldRead::Error => "mark_error",
        }
    }
}

/// The marks of one game (module docs): how many reads of each kind it has made. Monotone;
/// copied by `clone`; never read by game logic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldMarks {
    pub n: [u64; WORLD_READS],
}

impl WorldMarks {
    /// One read of kind `r`.
    #[inline(always)]
    pub fn mark(&mut self, r: WorldRead) {
        self.n[r as usize] = self.n[r as usize].wrapping_add(1);
    }

    /// Every kind's count summed (the signature's second half).
    pub fn total(&self) -> u64 {
        self.n.iter().fold(0u64, |a, &b| a.wrapping_add(b))
    }

    /// `other`'s counts added: a game that takes another's place in one episode (the env's exam)
    /// carries the episode's marks on, so they never go down.
    pub fn add(&mut self, other: &WorldMarks) {
        for (a, b) in self.n.iter_mut().zip(&other.n) {
            *a = a.wrapping_add(*b);
        }
    }
}

/// One read of kind `r` (`g.world.mark(r)`): unconditional, one add.
#[inline(always)]
pub fn mark(g: &mut Game, r: WorldRead) {
    g.world.mark(r);
}

/// A read of monster `m`'s current move by game logic (module docs, "A sampled move's readers"):
/// marked when the move is one the determinizer samples, and then a hidden read for the
/// free-kill guard too (`crate::free_kill`: a play that reads it before its kill is not free).
/// The guard notes a read of a move with no recorded belief as well
/// ([`crate::determinize::unseen_move`]: a state read in the middle of a fight; no world samples
/// it, so it is no mark, but the player never saw it either). One flag test in a game without
/// Runic Dome.
#[inline]
pub fn mark_move_read(g: &mut Game, m: crate::monsters::MonRef) {
    if g.mons.hidden {
        if crate::determinize::samples_move(g, m) {
            mark(g, WorldRead::MonsterMove);
            if g.fk.on {
                crate::free_kill::note_read(g, crate::free_kill::HiddenRead::MonsterMove);
            }
        } else if g.fk.on && crate::determinize::unseen_move(g, m) {
            crate::free_kill::note_read(g, crate::free_kill::HiddenRead::MonsterMove);
        }
    }
}

/// A read of a base damage rolled at construction that the player has not seen (module docs,
/// "An unseen rolled amount's readers"; the callers test `rolled_seen`): the number its
/// intent puts on screen.
#[inline]
pub fn mark_roll_read(g: &mut Game) {
    mark(g, WorldRead::RolledDamage);
}

/// [`mark_roll_read`] at the attack's hit: a hidden read for the free-kill guard too.
#[inline]
pub fn mark_roll_hit(g: &mut Game) {
    mark(g, WorldRead::RolledDamage);
    if g.fk.on {
        crate::free_kill::note_read(g, crate::free_kill::HiddenRead::RolledDamage);
    }
}

/// The digest columns of [`world_detail`]: the seed, the 13 streams (in [`Stream::ALL`]'s
/// order), R-COURIER's stream, `NeowEvent.rng`, then the structures.
pub const WORLD_DIGESTS: usize = 29;
/// The columns of [`world_detail`]: the digests, then one count per [`WorldRead`].
pub const WORLD_DETAIL: usize = WORLD_DIGESTS + WORLD_READS;

const D_SEED: usize = 0;
const D_STREAM: usize = 1;
const D_UNSEEDED: usize = 14;
const D_NEOW: usize = 15;
const D_LISTS: usize = 16;
const D_BOSS: usize = 17;
const D_POOLS: usize = 18;
const D_CHEST: usize = 19;
const D_SHOP: usize = 20;
const D_COLORLESS: usize = 21;
const D_POTION: usize = 22;
const D_CARD: usize = 23;
const D_REWARDS: usize = 24;
const D_DRAW: usize = 25;
const D_MOVES: usize = 26;
const D_ROLLS: usize = 27;
const D_TARGETS: usize = 28;

/// The names of [`world_detail`]'s columns.
pub const WORLD_DETAIL_NAMES: [&str; WORLD_DETAIL] = [
    "seed",
    "monsterRng",
    "mapRng",
    "eventRng",
    "merchantRng",
    "cardRng",
    "treasureRng",
    "relicRng",
    "potionRng",
    "monsterHpRng",
    "aiRng",
    "shuffleRng",
    "cardRandomRng",
    "miscRng",
    "logicUnseeded",
    "neowRng",
    "encounter_lists",
    "boss_list",
    "relic_pools",
    "chest_preroll",
    "shop_stock",
    "colorless_order",
    "potion_roll",
    "card_roll",
    "hidden_rewards",
    "draw_pile",
    "monster_moves",
    "rolled_damage",
    "waiting_targets",
    "mark_draw",
    "mark_seed",
    "mark_encounter_list",
    "mark_boss_list",
    "mark_relic_pool",
    "mark_chest",
    "mark_shop_stock",
    "mark_event",
    "mark_potion_roll",
    "mark_card_roll",
    "mark_colorless",
    "mark_hidden_reward",
    "mark_combat",
    "mark_monster_move",
    "mark_rolled_damage",
    "mark_error",
];

/// A 64-bit fold: `h` with `x` mixed in (splitmix64's finalizer over the sum; not the game's
/// RNG, and no game stream is touched).
#[inline]
fn fold(h: u64, x: u64) -> u64 {
    let mut z = h
        .wrapping_add(x)
        .wrapping_add(0x9E37_79B9_7F4A_7C15)
        .wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn stream_digest(r: &StsRandom) -> u64 {
    let (s0, s1) = r.state();
    fold(fold(fold(1, s0 as u64), s1 as u64), r.counter as u32 as u64)
}

/// Whether the room holds a shop whose stock no screen has shown (the determinizer's own test).
fn unseen_stock(g: &Game) -> bool {
    g.room.class == RoomClass::ShopRoom
        && g.room
            .shop
            .is_some_and(|sh| sh.merchant.is_some() && !sh.screen_opened)
}

/// The signature's components (module docs): [`WORLD_DIGESTS`] digests, one per resampled piece
/// of state (0 where the piece does not exist: no closed chest, no unseen stock, ...), then the
/// marks by kind. A search's diagnostics read it to say *which* piece a line touched; the test
/// "did this line read the world" is [`world_sig`].
pub fn world_detail(g: &Game) -> [u64; WORLD_DETAIL] {
    let mut d = [0u64; WORLD_DETAIL];
    d[D_SEED] = fold(2, g.seed as u64);
    for (i, s) in Stream::ALL.iter().enumerate() {
        d[D_STREAM + i] = stream_digest(g.rng.get(*s));
    }
    d[D_UNSEEDED] = stream_digest(&g.rng.logic_unseeded);
    d[D_NEOW] = g.rng.neow.as_ref().map_or(0, stream_digest);
    // The encounter lists, each with its length (an entry moved between them is seen).
    let mut h = fold(3, g.monster_list.len() as u64);
    for &e in &g.monster_list {
        h = fold(h, e as u64);
    }
    h = fold(h, g.elite_monster_list.len() as u64);
    for &e in &g.elite_monster_list {
        h = fold(h, e as u64);
    }
    d[D_LISTS] = h;
    let mut h = fold(4, g.boss_list.len() as u64);
    for &e in &g.boss_list {
        h = fold(h, e as u64);
    }
    d[D_BOSS] = h;
    let p = &g.relic_pools;
    let mut h = 5;
    for pool in [&p.common, &p.uncommon, &p.rare, &p.shop, &p.boss] {
        h = fold(h, pool.len() as u64);
        for &r in pool {
            h = fold(h, r.index() as u64);
        }
    }
    d[D_POOLS] = h;
    // A closed chest's pre-roll (a boss chest holds none: its relics are public once shown).
    if let Some(c) = &g.room.chest
        && !c.is_open
        && c.kind != ChestKind::Boss
    {
        let mut h = fold(6, c.kind as u64);
        h = fold(h, c.gold_reward as u64);
        h = fold(h, c.relic_reward.map_or(0, |r| r as u64 + 1));
        h = fold(h, c.gold_amt as u32 as u64);
        d[D_CHEST] = h;
    }
    // A stock no screen has shown: the cards (id, upgrades, price), relics and potions in order,
    // the purge.
    if unseen_stock(g) {
        let s = &g.ui.shop_screen;
        let mut h = fold(7, s.colored_cards.len() as u64);
        for sc in s.colored_cards.iter().chain(&s.colorless_cards) {
            let c = &g.cards[sc.card];
            h = fold(h, c.id.index() as u64);
            h = fold(h, c.times_upgraded as u32 as u64);
            h = fold(h, sc.price as u32 as u64);
        }
        h = fold(h, s.relics.len() as u64);
        for r in &s.relics {
            h = fold(h, r.relic.id.index() as u64);
            h = fold(h, r.price as u32 as u64);
        }
        h = fold(h, s.potions.len() as u64);
        for q in &s.potions {
            h = fold(h, q.potion.id.index() as u64);
            h = fold(h, q.price as u32 as u64);
        }
        h = fold(h, s.purge_available as u64);
        h = fold(h, s.actual_purge_cost as u32 as u64);
        d[D_SHOP] = h;
    }
    let o = &g.colorless_order;
    if o.shuffled {
        let mut h = fold(8, o.len as u64);
        for &c in &o.ids[..o.len as usize] {
            h = fold(h, c.index() as u64);
        }
        d[D_COLORLESS] = h;
    }
    if let Some(r) = g.know.potion_roll {
        d[D_POTION] = fold(fold(9, r.delta as u32 as u64), r.chance as u32 as u64);
    }
    // While hidden card rarities are recorded, the counter (what each world rolls again) and
    // the record.
    if let Some(r) = g.know.card_roll {
        let mut h = fold(
            fold(14, g.rng.card_blizz_randomizer as u32 as u64),
            r.start as u32 as u64,
        );
        for c in r.draws() {
            h = fold(h, c.n as u64);
            h = fold(h, c.rare as u32 as u64);
            h = fold(h, c.uncommon as u32 as u64);
            h = fold(h, c.shown as u64);
        }
        d[D_CARD] = h;
    }
    // A combat event's pre-drawn rewards no screen has shown.
    let mut h = 0u64;
    for (i, it) in g.room.rewards.iter().enumerate() {
        match it.hidden {
            Some(HiddenDraw::Relic { .. }) => {
                h = fold(
                    fold(h ^ 10, i as u64),
                    it.relic.as_ref().map_or(0, |r| r.id.index() as u64 + 1),
                );
            }
            Some(HiddenDraw::Gold { rolled, .. }) => {
                h = fold(fold(h ^ 11, i as u64), rolled as u32 as u64);
            }
            None => {}
        }
    }
    d[D_REWARDS] = h;
    // The draw pile's order (the determinizer permutes its unknown positions whatever the phase;
    // a pile no one will read again, after a fight, still counts while it lies there).
    let mut h = fold(12, g.player.draw.len() as u64);
    for &c in &g.player.draw {
        h = fold(h, c.0 as u64);
    }
    d[D_DRAW] = h;
    // The monsters' current moves the determinizer samples (Runic Dome: 0 without it, and when
    // every belief is certain), in the beliefs' order (the order of the sets: public).
    if g.mons.hidden {
        let mut h = 0u64;
        for b in &g.mons.beliefs {
            if !crate::determinize::samples_move(g, b.m) {
                continue;
            }
            h = fold(h ^ 15, b.m.0 as u64);
            if let Some(mv) = crate::determinize::monster(g, b.m).and_then(|mo| mo.move_) {
                h = fold(h, mv.next_move as u8 as u64);
                h = fold(h, mv.intent as u64);
                h = fold(h, mv.base_damage as u32 as u64);
                h = fold(h, mv.multiplier as u32 as u64);
                h = fold(h, mv.is_multi_damage as u64);
            }
        }
        d[D_MOVES] = h;
    }
    // The base damages rolled at construction that a world draws again (0 with none unseen),
    // in the group's order, the monsters a queued spawn holds after it.
    let mut h = 0u64;
    for mo in g.mons.list.iter().chain(&g.mons.pending) {
        if let Some((r, _)) = crate::determinize::unseen_roll(g, mo) {
            h = fold(h ^ 16, mo.r.0 as u64);
            h = fold(h, mo.damage[r.slot].base as u32 as u64);
        }
    }
    d[D_ROLLS] = h;
    // The waiting autoplays' random targets a world draws again (0 with none waiting).
    let mut h = 0u64;
    for (_, m) in crate::determinize::waiting_targets(g) {
        h = fold(h ^ 17, m.map_or(0, |m| m.0 as u64 + 1));
    }
    d[D_TARGETS] = h;
    d[WORLD_DIGESTS..].copy_from_slice(&g.world.n);
    d
}

/// The world-dependence signature (module docs): `[digest of the resampled state, marks]`. Equal
/// signatures of a determinized root and of a line played from it say the line read nothing of
/// the world. Not for an observation: the digest is a function of hidden state.
pub fn world_sig(g: &Game) -> [u64; 2] {
    let d = world_detail(g);
    let mut h = 13u64;
    for &x in &d[..WORLD_DIGESTS] {
        h = fold(h, x);
    }
    [h, g.world.total()]
}

/// Whether the engine has stopped the game (`Game::error` is set). The one piece of state a
/// determinization can set in one world alone that the signature of a **root** does not show: a
/// regeneration that fails (a list's roll that falls short under a content mask) stops that
/// world's game, its marks put back as found and its mask the other worlds'. The first step of
/// such a world is marked ([`WorldRead::Error`]), so *its own* line is never taken for unread;
/// but another world's line that read nothing says nothing of it. A search that plays one world
/// for all of a root's worlds therefore asks this of **every** determinized root slot first and
/// plays every world of a root any of whose worlds is stopped
/// (`VecEnvCore::pool_stopped`).
pub fn stopped(g: &Game) -> bool {
    g.error.is_some()
}

/// The pass's conservative marks (module docs), taken at its start and again at its end
/// (`dungeons::abstract_dungeon::pass`): the room in COMBAT, or holding an event with private
/// pre-rolled state.
#[inline]
pub fn mark_pass(g: &mut Game) {
    if g.room.phase == RoomPhase::Combat {
        mark(g, WorldRead::Combat);
    }
    if let Some(e) = &g.room.event
        && crate::events::hidden_preroll(e.id)
    {
        mark(g, WorldRead::Event);
    }
}

const _: () = {
    assert!(Stream::ALL.len() == D_UNSEEDED - D_STREAM);
    assert!(WorldRead::Error as usize + 1 == WORLD_READS);
};
