//! Java: (none; M1 plan `docs/research/2026-09-27-m1-plan.md` Decision 8 and track TO-X-1) —
//! the content mask of oracle mode O9 (Masked), the bitset `{"mode":"masked","bits":…}` of
//! protocol.md §4.3.1 carries.
//!
//! - [`ContentMask`]: one bit per vocabulary id, in the order and sizes of `ids.lock`
//!   (`crates/sts-generated/src/ids.lock`, the generated tables' vocabulary lock):
//!   cards 512, relics 256, potions 64, monsters 128, encounters 128, events 128 bits, each family
//!   at the offset of [`Family::offset`], ids at their `ids.lock` index, LSB-first within a byte
//!   (bit `i` of the mask is bit `i % 8` of byte `i / 8`). 1216 bits = [`BYTES`] = 152 bytes,
//!   carried as standard padded base64 ([`ContentMask::to_base64`]: RFC 4648 §4, 204
//!   characters). Bits past a family's allocated ids are reserved and must be 0.
//! - [`ContentMask::implemented`]: the ids whose content modules are `PORTED` (Decision 1):
//!   cards, relics, potions, monsters, encounters and events through their `is_implemented`, and
//!   Prismatic Shard (R-SHARD: its place in the shop pool is the game's, its purchase never legal;
//!   its class stays unported).
//! - What the oracle accepts under a mask, mirrored here so the lockstep driver and
//!   `cargo xtask o9-check` can predict it (the Java side is `java/oracle/src/sts/oracle/O9.java`;
//!   the two give byte-identical messages):
//!   - [`ContentMask::run_refusal`]: a `new_run` (any `stop`; `none` since M5) honours every
//!     family at its constructor point ([`M3_FILTERED`]); the mask must be able to fill
//!     Exordium's monster lists and leave a boss, and a later act it closes
//!     ([`ContentMask::act_closed`]) ends the episode at that act's transition;
//!   - [`ContentMask::new_run_refusal`]: `dump lists` (M1's rule; a `stop = "none"` `new_run`
//!     until M5) honours only the Act-1 hallway and elite encounter bits; every other bit must
//!     be 1, and the allowed Act-1 lists must be able to fill Exordium's monster lists
//!     (Decision 8);
//!   - [`ContentMask::spec_refusal`]: `scenario` records the mask and installs no monster-list
//!     filter, but refuses a spec whose encounter, deck card, relic or potion has its bit off;
//!     an accepted spec's card pools lose the masked-off cards (M2 T2:
//!     `crate::spec::start_combat_in`, `Game::content_mask`).
//!
//! `content_mask_id` stays 0 in M1: no env config uses a mask yet.

use std::fmt;

use crate::cards::abstract_card;
use crate::export_line::Content;
use crate::generated::enums::{CardRarity, CardTags, CardType, PlayerClass, PotionRarity};
use crate::generated::ids::{CardId, EncounterId, EventId, MonsterId, PotionId, RelicId};
use crate::generated::lists::{ACTS, Weighted};
use crate::generated::pools;
use crate::generated::schema_sizes::{self, Vocab};
use crate::helpers::monster_helper;
use crate::spec::CombatSpec;
use crate::{monsters, potions, relics};

/// One vocabulary family of the mask, in bitset order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Cards,
    Relics,
    Potions,
    Monsters,
    Encounters,
    Events,
}

impl Family {
    /// Bitset order (protocol.md §4.3.1).
    pub const ALL: [Family; 6] = [
        Family::Cards,
        Family::Relics,
        Family::Potions,
        Family::Monsters,
        Family::Encounters,
        Family::Events,
    ];

    /// The `ids.lock` family name.
    pub const fn name(self) -> &'static str {
        self.vocab().name
    }

    /// The singular noun messages use (`card "Anger" is off`).
    pub const fn noun(self) -> &'static str {
        match self {
            Family::Cards => "card",
            Family::Relics => "relic",
            Family::Potions => "potion",
            Family::Monsters => "monster",
            Family::Encounters => "encounter",
            Family::Events => "event",
        }
    }

    const fn vocab(self) -> Vocab {
        match self {
            Family::Cards => schema_sizes::CARDS,
            Family::Relics => schema_sizes::RELICS,
            Family::Potions => schema_sizes::POTIONS,
            Family::Monsters => schema_sizes::MONSTERS,
            Family::Encounters => schema_sizes::ENCOUNTERS,
            Family::Events => schema_sizes::EVENTS,
        }
    }

    /// Bits the family occupies (its allocated `ids.lock` size).
    pub const fn size(self) -> usize {
        self.vocab().size
    }

    /// Ids allocated now; the bits from here to [`Family::size`] are reserved (always 0).
    pub const fn count(self) -> usize {
        self.vocab().count
    }

    /// The family's first bit.
    pub const fn offset(self) -> usize {
        let mut off = 0;
        let mut i = 0;
        while i < Family::ALL.len() {
            if Family::ALL[i] as u8 == self as u8 {
                return off;
            }
            off += Family::ALL[i].size();
            i += 1;
        }
        off
    }

    /// The game's string id of `index` (`ids.lock`), if allocated.
    pub fn java_id(self, index: usize) -> Option<&'static str> {
        match self {
            Family::Cards => CardId::from_index(index).map(CardId::java_id),
            Family::Relics => RelicId::from_index(index).map(RelicId::java_id),
            Family::Potions => PotionId::from_index(index).map(PotionId::java_id),
            Family::Monsters => MonsterId::from_index(index).map(MonsterId::java_id),
            Family::Encounters => EncounterId::from_index(index).map(EncounterId::java_id),
            Family::Events => EventId::from_index(index).map(EventId::java_id),
        }
    }
}

/// Bits in a mask: the sum of the family sizes.
pub const BITS: usize = Family::Events.offset() + Family::Events.size();
/// Bytes in a mask.
pub const BYTES: usize = BITS / 8;
/// Characters of its base64 form (padded).
pub const BASE64_LEN: usize = BYTES.div_ceil(3) * 4;

const _: () = assert!(BITS == 1216 && BYTES == 152 && BASE64_LEN == 204);

/// A mask that is not a valid O9 bitset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentError(pub String);

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ContentError {}

/// M3: the families whose constructor filter (DESIGN §7.8) has landed on both sides, so
/// [`ContentMask::run_refusal`] no longer refuses a masked-off id of theirs ("arrives at M3") for
/// an act-bounded run (`stop` `act_end` or `combat_end`). `Game::new_run` applies every filter
/// point under its mask (the relics through `relicsToRemoveOnStart`, the card, potion, event,
/// shrine and boss lists at `BlightHelper.initialize`, the one-time events after Exordium fills
/// them, every monster-list roll), and the oracle the same points (`O9.buildsUnderMask`).
/// Monsters have no point of their own: a run meets a monster through an encounter. The monster
/// lists and the boss list honour the encounter bits; an event's own fight is hard-coded (The
/// Mushroom Lair, J:events/exordium/Mushrooms.java:62; Dead Adventurer's,
/// J:events/exordium/DeadAdventurer.java:112) and neither side checks its encounter or monster
/// bits (the event's bit is what keeps it out). Every family since the canonical
/// format-2 flip (M3 track F). Must equal the oracle's `O9.M3_FILTERED` (o9-check T2 and T5
/// compare the refusals).
pub const M3_FILTERED: &[Family] = &Family::ALL;

/// The keys `getShrine` can pick in every Act-1 state (J:dungeons/AbstractDungeon.java:2016-2077):
/// Exordium's shrine list (J:dungeons/Exordium.java:227-234) and the one-time events whose
/// condition holds in Exordium whatever the player has (the `default` branch, and FaceTrader's
/// `id.equals("Exordium")`). Note For Yourself is left out: it is in the list below A15 only
/// (`isNoteForYourselfAvailable`).
pub const ACT1_ALWAYS_ELIGIBLE_SHRINE_SIDE: [EventId; 11] = [
    EventId::MatchAndKeep,
    EventId::GoldenShrine,
    EventId::Transmorgrifier,
    EventId::Purifier,
    EventId::UpgradeShrine,
    EventId::WheelOfChange,
    EventId::AccursedBlacksmith,
    EventId::BonfireElementals,
    EventId::FaceTrader,
    EventId::Lab,
    EventId::WeMeetAgain,
];

/// The O9 content bitset (module docs).
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ContentMask {
    bytes: [u8; BYTES],
}

impl fmt::Debug for ContentMask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ContentMask({})", self.to_base64())
    }
}

impl ContentMask {
    /// No content allowed.
    pub const fn empty() -> ContentMask {
        ContentMask { bytes: [0; BYTES] }
    }

    /// Every allocated id allowed (reserved bits stay 0).
    pub fn all() -> ContentMask {
        let mut m = ContentMask::empty();
        for f in Family::ALL {
            for i in 0..f.count() {
                m.set(f, i, true);
            }
        }
        m
    }

    /// What the engine implements now (module docs): cards, relics, potions, monsters,
    /// encounters and events through their `is_implemented`. Prismatic Shard is allowed too
    /// (R-SHARD, docs/DEVIATIONS.md §8; the user, 2026-10-07): its class is never ported (its
    /// any-colour card rewards are out of scope), but what the engine does with it is the game's
    /// (it stays in the shop pool and a shop offers it; its purchase is never legal,
    /// `shop_screen::never_bought`), so a masked run keeps it in the pool as an exact one does. A
    /// spec holding it is still refused (`CombatSpec::validate`: not ported).
    pub fn implemented() -> ContentMask {
        let mut m = ContentMask::empty();
        for c in CardId::ALL {
            m.set(Family::Cards, c.index(), abstract_card::is_implemented(c));
        }
        for r in RelicId::ALL {
            let on = relics::is_implemented(r) || crate::shop::shop_screen::never_bought(r);
            m.set(Family::Relics, r.index(), on);
        }
        for p in PotionId::ALL {
            m.set(Family::Potions, p.index(), potions::is_implemented(p));
        }
        for x in MonsterId::ALL {
            m.set(Family::Monsters, x.index(), monsters::is_implemented(x));
        }
        for e in EncounterId::ALL {
            m.set(
                Family::Encounters,
                e.index(),
                monster_helper::is_implemented(e),
            );
        }
        for e in EventId::ALL {
            m.set(Family::Events, e.index(), crate::events::is_implemented(e));
        }
        m
    }

    /// The raw bytes (LSB-first bit order).
    pub fn bytes(&self) -> &[u8; BYTES] {
        &self.bytes
    }

    /// A mask from its raw bytes; reserved bits must be 0.
    pub fn from_bytes(bytes: &[u8]) -> Result<ContentMask, ContentError> {
        let bytes: [u8; BYTES] = bytes.try_into().map_err(|_| {
            ContentError(format!(
                "a content mask has {BYTES} bytes, not {}",
                bytes.len()
            ))
        })?;
        let m = ContentMask { bytes };
        for f in Family::ALL {
            if let Some(i) = (f.count()..f.size()).find(|&i| m.get(f, i)) {
                return Err(ContentError(format!(
                    "content mask: reserved bit set ({} index {i}; {} are allocated)",
                    f.name(),
                    f.count()
                )));
            }
        }
        Ok(m)
    }

    fn bit(f: Family, index: usize) -> usize {
        assert!(index < f.size(), "{} index {index} out of range", f.name());
        f.offset() + index
    }

    /// Whether `index` of family `f` is allowed.
    pub fn get(&self, f: Family, index: usize) -> bool {
        let b = Self::bit(f, index);
        self.bytes[b / 8] >> (b % 8) & 1 == 1
    }

    /// Sets `index` of family `f`. Panics on a reserved index (at or past [`Family::count`]).
    pub fn set(&mut self, f: Family, index: usize, on: bool) {
        assert!(
            index < f.count(),
            "{} index {index} is reserved ({} are allocated)",
            f.name(),
            f.count()
        );
        let b = Self::bit(f, index);
        if on {
            self.bytes[b / 8] |= 1 << (b % 8);
        } else {
            self.bytes[b / 8] &= !(1 << (b % 8));
        }
    }

    pub fn card(&self, id: CardId) -> bool {
        self.get(Family::Cards, id.index())
    }

    pub fn relic(&self, id: RelicId) -> bool {
        self.get(Family::Relics, id.index())
    }

    pub fn potion(&self, id: PotionId) -> bool {
        self.get(Family::Potions, id.index())
    }

    pub fn monster(&self, id: MonsterId) -> bool {
        self.get(Family::Monsters, id.index())
    }

    pub fn encounter(&self, id: EncounterId) -> bool {
        self.get(Family::Encounters, id.index())
    }

    pub fn event(&self, id: EventId) -> bool {
        self.get(Family::Events, id.index())
    }

    /// Standard padded base64 of the bytes (RFC 4648 §4), [`BASE64_LEN`] characters.
    pub fn to_base64(&self) -> String {
        base64_encode(&self.bytes)
    }

    /// The inverse of [`ContentMask::to_base64`], strict: only the canonical encoding of a
    /// [`BYTES`]-byte mask (standard alphabet, `=` padding, zero unused bits) with no reserved
    /// bit set is accepted.
    pub fn from_base64(s: &str) -> Result<ContentMask, ContentError> {
        let bytes = base64_decode(s).map_err(|e| ContentError(format!("content.bits: {e}")))?;
        if bytes.len() != BYTES {
            return Err(ContentError(format!(
                "content.bits: decodes to {} bytes; a content mask has {BYTES}",
                bytes.len()
            )));
        }
        ContentMask::from_bytes(&bytes)
    }

    /// The export-line / protocol form, `{"mode":"masked","bits":…}`.
    pub fn to_content(&self) -> Content {
        Content::Masked {
            bits: self.to_base64(),
        }
    }

    /// The mask of a content mode: `None` for exact content.
    pub fn from_content(c: &Content) -> Result<Option<ContentMask>, ContentError> {
        match c {
            Content::Exact => Ok(None),
            Content::Masked { bits } => ContentMask::from_base64(bits).map(Some),
        }
    }

    /// Why the oracle refuses a `scenario` under this mask (`unsupported`, M1 plan Decision
    /// 8), or `None`: the spec's encounter, then its deck cards, relics and potions, in spec
    /// order, must each have their bit on. The message is O9.java's.
    pub fn spec_refusal(&self, spec: &CombatSpec) -> Option<String> {
        let off = |noun: &str, id: &str| Some(format!("masked content: {noun} \"{id}\" is off"));
        // A rest site (an Act-4 start, HL-ENG) holds no encounter; its act's are checked below.
        if spec.room.has_fight() && !self.encounter(spec.encounter) {
            return off("encounter", spec.encounter.java_id());
        }
        if let Some(c) = spec.deck.iter().find(|c| !self.card(c.id)) {
            return off("card", c.id.java_id());
        }
        if let Some(r) = spec.relics.iter().find(|r| !self.relic(r.id)) {
            return off("relic", r.id.java_id());
        }
        if let Some(p) = spec.potions.iter().flatten().find(|&&p| !self.potion(p)) {
            return off("potion", p.java_id());
        }
        // An act started from the spec (M3, `stop = act_end`; M5, `none` too) builds its
        // dungeons under the mask (the oracle arms the same filter points for it,
        // `O9.buildsUnderMask`), Act 1's and every later one up to the spec's act, so each must be
        // able to fill its lists and leave a boss: rule 2 of `run_refusal` for Act 1, then
        // `act_closed` for the later acts, the same messages (`O9.checkScenario`).
        if spec.stop != crate::game::Stop::CombatEnd {
            return (1..=spec.act).find_map(|a| self.act_closed_for(a, spec.character));
        }
        None
    }

    /// Why the oracle refuses a `new_run` with `stop` under this mask (`unsupported`), or
    /// `None`: every run builds its dungeons under the mask, so rule 1 of
    /// [`ContentMask::new_run_refusal`] skips the families of [`M3_FILTERED`] (all of them) and
    /// rule 2 is [`ContentMask::act1_closed`] (the boss list is filtered too). Since M5 a
    /// `stop = "none"` run takes the same rule: each later act is checked at its transition
    /// ([`ContentMask::act_closed`]; a closed one ends the episode there, UNIMPLEMENTED on both
    /// sides), so `stop` no longer matters. The message is O9.java's `checkNewRun`.
    pub fn run_refusal(&self, stop: crate::game::Stop) -> Option<String> {
        self.run_refusal_for(stop, PlayerClass::Ironclad)
    }

    /// [`ContentMask::run_refusal`] for a run of `class`: the pool rules judge that class's
    /// pools ([`ContentMask::pool_problems_for`]; the oracle's `O9.checkNewRun` with the run's
    /// class).
    pub fn run_refusal_for(&self, _stop: crate::game::Stop, class: PlayerClass) -> Option<String> {
        self.rule1(M3_FILTERED)
            .or_else(|| self.act1_closed_for(class))
    }

    /// Why the oracle refuses a `dump lists` under this mask (`unsupported`, M1 plan Decision 8;
    /// a `stop = "none"` `new_run` until M5), or `None` (a run: [`ContentMask::run_refusal`]). The
    /// message is O9.java's:
    ///
    /// 1. every bit other than the Act-1 hallway and elite encounters' must be 1, checked per
    ///    family in bitset order, the first off id named: `O9 filtering of <family> arrives at
    ///    M3 (<noun> "<id>" is off)`; for encounters the family reads "encounters outside Act
    ///    1's hallway and elite lists" (bosses are not rolled through `normalizeWeights`, and
    ///    the Act 2-3 filter arrives at M3);
    /// 2. the allowed Act-1 lists must be able to fill Exordium's lists (J:dungeons/
    ///    AbstractDungeon.java:1104-1143): at least 3 weak and 3 strong encounters (the
    ///    two-back rule of `populateMonsterList`), at least 2 elites (no repeat), and for every
    ///    allowed weak encounter an allowed strong one outside its `generateExclusions`
    ///    (J:dungeons/Exordium.java:152-172; `populateFirstStrongEnemy` rerolls until one
    ///    is found). Otherwise: `masked bitset closes act 1: <problem>; <problem>…`.
    pub fn new_run_refusal(&self) -> Option<String> {
        if let Some(r) = self.rule1(&[]) {
            return Some(r);
        }
        let problems = self.act1_problems();
        if problems.is_empty() {
            None
        } else {
            Some(format!(
                "masked bitset closes act 1: {}",
                problems.join("; ")
            ))
        }
    }

    /// Rule 1 of [`ContentMask::new_run_refusal`] over the families outside `filtered`: the
    /// first off id outside the Act-1 hallway and elite lists.
    fn rule1(&self, filtered: &[Family]) -> Option<String> {
        let lists = Act1Lists::get();
        for f in Family::ALL {
            if filtered.contains(&f) {
                continue; // M3: the family's filter is installed at its constructor point
            }
            let off = (0..f.count()).find(|&i| {
                !self.get(f, i)
                    && (f != Family::Encounters || !lists.filterable(EncounterId::ALL[i]))
            });
            if let Some(i) = off {
                let what = match f {
                    Family::Encounters => {
                        "encounters outside Act 1's hallway and elite lists".to_string()
                    }
                    _ => f.name().to_string(),
                };
                return Some(format!(
                    "O9 filtering of {what} arrives at M3 ({} \"{}\" is off)",
                    f.noun(),
                    f.java_id(i).unwrap_or("?")
                ));
            }
        }
        None
    }

    /// Why a run's Act 1 cannot be built and played under this mask (DESIGN §7.8 "When a list
    /// cannot be filled"), or `None`: [`ContentMask::act1_problems`] (the reroll loops of the
    /// monster lists must end), `no allowed boss encounter` (the filtered `bossList` must have a
    /// head for `setBoss`), then [`ContentMask::pool_problems`] (the redraw loops over the
    /// filtered card and potion pools must end, and the first `?` room must find an event). The
    /// message is `masked bitset closes act 1: <problem>; …`, as the oracle's `O9.act1Closed`
    /// writes it (`checkDungeon`, an act-bounded `checkNewRun`, an act start's
    /// `checkScenario`). `Game::new_run` ends the episode there instead of rolling lists that
    /// would never fill or pools that would hang a later draw.
    pub fn act1_closed(&self) -> Option<String> {
        self.act1_closed_for(PlayerClass::Ironclad)
    }

    /// [`ContentMask::act1_closed`] for a run of `class` ([`ContentMask::pool_problems_for`]).
    pub fn act1_closed_for(&self, class: PlayerClass) -> Option<String> {
        let mut problems = self.act1_problems();
        let lists = Act1Lists::get();
        if !lists.bosses.iter().any(|&b| self.encounter(b)) {
            problems.push("no allowed boss encounter".to_string());
        }
        problems.extend(self.pool_problems_for(class));
        if problems.is_empty() {
            None
        } else {
            Some(format!(
                "masked bitset closes act 1: {}",
                problems.join("; ")
            ))
        }
    }

    /// The pool rules of an act built under this mask (S1 of the format-2 review), in order;
    /// each keeps a Java redraw loop over a filtered pool finite (the full pools pass them all):
    ///
    /// 1. each red rarity (common, uncommon, rare) keeps at least as many cards as the largest
    ///    reward draws: `getRewardCards` takes 3 cards plus Question Card's one
    ///    (`changeNumberOfCardsInReward`, J:relics/QuestionCard.java:25-27; counted only while
    ///    its bit is on), all possibly of one rarity, and redraws a duplicate id
    ///    (J:dungeons/AbstractDungeon.java:1529-1575); Neow's draws take 3
    ///    (J:neow/NeowReward.java:341-370);
    /// 2. the merchant (J:shop/Merchant.java:56-90): two different attacks and two different
    ///    skills, each `getCardFromPool(rollRarity(), type, true)`, whose COMMON case falls
    ///    through only to the curse pool (null, then `makeCopy()` throws;
    ///    J:dungeons/AbstractDungeon.java:1649-1687), so the common pool keeps 2 attacks and 2
    ///    skills; a power falls through COMMON → UNCOMMON → RARE and back, so the uncommon or
    ///    the rare pool keeps one;
    /// 3. each potion rarity keeps a potion (`returnRandomPotion(rarity, limited)` redraws until
    ///    the rarity comes up, J:dungeons/AbstractDungeon.java:853-866), and with `limited`
    ///    (Entropic Brew) a Fruit Juice is redrawn, so the rare potions keep one besides it;
    /// 4. each colorless rarity a draw asks for keeps 3 cards: Neow's colorless rewards deal 3
    ///    different uncommons or 3 different rares (J:neow/NeowReward.java:311-339), the shop one
    ///    of each;
    /// 5. the in-combat choices (`DiscoveryAction`, `CodexAction`, the Attack, Skill and Power
    ///    potions: three different non-HEALING cards, of a type for the potions,
    ///    J:actions/unique/DiscoveryAction.java:101-135; the Colorless Potion and Toolbox's
    ///    `ChooseOneColorless`, three different non-HEALING colorless cards,
    ///    J:actions/utility/ChooseOneColorless.java:65-70) keep 3 cards of each type and 3
    ///    colorless ones;
    /// 6. the first `?` room finds an event: `getShrine` picks from the shrine list and the
    ///    one-time events eligible now and throws on none (J:dungeons/AbstractDungeon.java:
    ///    2016-2077), and every event roll can reach it (`getEvent` falls back to it), so the
    ///    mask keeps an Exordium shrine or a one-time event eligible in every Act-1 state
    ///    (Accursed Blacksmith, Bonfire Elementals, FaceTrader, Lab, WeMeetAgain; Note For
    ///    Yourself is in the list below A15 only). Later rooms consume the lists: a run that empties
    ///    them stops UNIMPLEMENTED in the engine (`events::get_shrine`, DESIGN §7.8), as the
    ///    unmasked game could only after twelve shrine rolls in one act.
    pub fn pool_problems(&self) -> Vec<String> {
        self.pool_problems_for(PlayerClass::Ironclad)
    }

    /// [`ContentMask::pool_problems`] for a run of `class` (the audit's A12, S10): the card pools
    /// are the class's colour (`player.getCardPool`, the generated `PlayerClass::pools`) and the
    /// potions `PotionHelper.getPotions(class, false)`; the colorless pool, the in-combat rules and
    /// the events are every class's. The Ironclad's are [`pools::COMMON_CARD_POOL`] and the rest
    /// (`pools::BY_CLASS`'s first entry), so its answers are the ones `pool_problems` gave.
    pub fn pool_problems_for(&self, class: PlayerClass) -> Vec<String> {
        let mut p = Vec::new();
        let cp = class.pools();
        let red = |pool: &[CardId]| -> Vec<CardId> {
            pool.iter().copied().filter(|&c| self.card(c)).collect()
        };
        let common = red(cp.common_card_pool);
        let uncommon = red(cp.uncommon_card_pool);
        let rare = red(cp.rare_card_pool);
        let reward = 3 + usize::from(self.relic(RelicId::QuestionCard));
        for (name, l) in [
            ("common", &common),
            ("uncommon", &uncommon),
            ("rare", &rare),
        ] {
            if l.len() < reward {
                p.push(format!(
                    "fewer than {reward} allowed {name} cards ({})",
                    l.len()
                ));
            }
        }
        let of_type =
            |l: &[CardId], t: CardType| l.iter().filter(|c| c.def().card_type == t).count();
        for (t, name) in [(CardType::Attack, "attacks"), (CardType::Skill, "skills")] {
            let n = of_type(&common, t);
            if n < 2 {
                p.push(format!("fewer than 2 allowed common {name} ({n})"));
            }
        }
        if of_type(&uncommon, CardType::Power) + of_type(&rare, CardType::Power) == 0 {
            p.push("no allowed uncommon or rare power".to_string());
        }
        let potions: Vec<PotionId> = cp
            .potion_pool
            .iter()
            .copied()
            .filter(|&q| self.potion(q))
            .collect();
        for (r, name) in [
            (PotionRarity::Common, "common"),
            (PotionRarity::Uncommon, "uncommon"),
            (PotionRarity::Rare, "rare"),
        ] {
            if !potions.iter().any(|q| q.def().rarity == r) {
                p.push(format!("no allowed {name} potion"));
            }
        }
        if potions.iter().any(|q| q.def().rarity == PotionRarity::Rare)
            && !potions
                .iter()
                .any(|&q| q.def().rarity == PotionRarity::Rare && q != PotionId::FruitJuice)
        {
            p.push("no allowed rare potion but Fruit Juice".to_string());
        }
        let colorless = red(pools::COLORLESS_CARD_POOL);
        for (r, name) in [
            (CardRarity::Uncommon, "uncommon"),
            (CardRarity::Rare, "rare"),
        ] {
            let n = colorless.iter().filter(|c| c.def().rarity == r).count();
            if n < 3 {
                p.push(format!("fewer than 3 allowed {name} colorless cards ({n})"));
            }
        }
        let healing = |c: &CardId| c.def().base.has_tag(CardTags::Healing);
        let in_combat: Vec<CardId> = common
            .iter()
            .chain(&uncommon)
            .chain(&rare)
            .copied()
            .filter(|c| !healing(c))
            .collect();
        for (t, name) in [
            (CardType::Attack, "attacks"),
            (CardType::Skill, "skills"),
            (CardType::Power, "powers"),
        ] {
            let n = of_type(&in_combat, t);
            if n < 3 {
                p.push(format!("fewer than 3 allowed non-healing {name} ({n})"));
            }
        }
        let n = colorless.iter().filter(|c| !healing(c)).count();
        if n < 3 {
            p.push(format!(
                "fewer than 3 allowed non-healing colorless cards ({n})"
            ));
        }
        if !ACT1_ALWAYS_ELIGIBLE_SHRINE_SIDE
            .iter()
            .any(|&e| self.event(e))
        {
            p.push("no allowed Act 1 shrine or always-eligible one-time event".to_string());
        }
        p
    }

    /// The Act-1 validity problems of rule 2 of [`ContentMask::new_run_refusal`], in order.
    pub fn act1_problems(&self) -> Vec<String> {
        let lists = Act1Lists::get();
        let allowed = |l: &[Weighted]| -> Vec<EncounterId> {
            l.iter()
                .map(|w| w.encounter)
                .filter(|&e| self.encounter(e))
                .collect()
        };
        let weak = allowed(lists.weak);
        let strong = allowed(lists.strong);
        let elites = allowed(lists.elites);
        let mut p = Vec::new();
        if weak.len() < 3 {
            p.push(format!(
                "fewer than 3 allowed weak encounters ({})",
                weak.len()
            ));
        }
        if strong.len() < 3 {
            p.push(format!(
                "fewer than 3 allowed strong encounters ({})",
                strong.len()
            ));
        }
        if elites.len() < 2 {
            p.push(format!(
                "fewer than 2 allowed elite encounters ({})",
                elites.len()
            ));
        }
        for &w in &weak {
            let ex = exordium_exclusions(w);
            if strong.iter().all(|s| ex.contains(s)) {
                p.push(format!(
                    "no allowed strong encounter may follow weak \"{}\"",
                    w.java_id()
                ));
            }
        }
        p
    }
}

/// Exordium's monster-list pools (`ACTS[0]`, J:dungeons/Exordium.java:113-149): the raw lists
/// of `generateWeakEnemies`, `generateStrongEnemies` and `generateElites`.
pub struct Act1Lists {
    pub weak: &'static [Weighted],
    pub strong: &'static [Weighted],
    pub elites: &'static [Weighted],
    /// `initializeBoss`'s list before its shuffle (J:dungeons/Exordium.java:187-189).
    pub bosses: &'static [EncounterId],
}

impl Act1Lists {
    /// From the generated tables: Exordium's four calls are weak (3), first strong, strong
    /// (12) and elites (10), in `generateMonsters` order.
    pub fn get() -> Act1Lists {
        let calls = ACTS[0].monster_list_calls;
        assert_eq!(ACTS[0].dungeon_id, "Exordium");
        assert!(
            calls.len() == 4
                && !calls[0].elites
                && calls[0].count == 3
                && calls[1].first_strong
                && calls[2].count == 12
                && calls[3].elites,
            "generated Exordium monster-list calls changed shape"
        );
        Act1Lists {
            weak: calls[0].raw,
            strong: calls[2].raw,
            elites: calls[3].raw,
            bosses: ACTS[0].bosses_unshuffled,
        }
    }

    /// Whether `e` is in one of the three lists: the bits `new_run` honours in M1.
    pub fn filterable(&self, e: EncounterId) -> bool {
        [self.weak, self.strong, self.elites]
            .iter()
            .any(|l| l.iter().any(|w| w.encounter == e))
    }
}

/// `Exordium.generateExclusions()` (J:dungeons/Exordium.java:152-172) keyed by the last
/// `monsterList` entry: the strong encounters `populateFirstStrongEnemy` may not pick next.
/// Java's `"Looter"` case falls through to `break`.
pub fn exordium_exclusions(last: EncounterId) -> &'static [EncounterId] {
    use EncounterId as E;
    match last {
        E::Looter => &[E::ExordiumThugs],
        E::BlueSlaver => &[E::RedSlaver, E::ExordiumThugs],
        E::Louse2 => &[E::Louse3],
        E::SmallSlimes => &[E::LargeSlime, E::LotsOfSlimes],
        _ => &[],
    }
}

/// `TheCity.generateExclusions()` (J:dungeons/TheCity.java:129-145) keyed by the last
/// `monsterList` entry. `"Chosen"` is the last case, so it needs no `break`.
pub fn the_city_exclusions(last: EncounterId) -> &'static [EncounterId] {
    use EncounterId as E;
    match last {
        E::SphericGuardian => &[E::SentryAndSphere],
        E::Byrds3 => &[E::ChosenAndByrds],
        E::Chosen => &[E::ChosenAndByrds, E::CultistAndChosen],
        _ => &[],
    }
}

/// `TheBeyond.generateExclusions()` (J:dungeons/TheBeyond.java:124-139) keyed by the last
/// `monsterList` entry. 3 Darklings is in both the weak and the strong list, so it excludes
/// itself.
pub fn the_beyond_exclusions(last: EncounterId) -> &'static [EncounterId] {
    use EncounterId as E;
    match last {
        E::Darklings3 => &[E::Darklings3],
        E::OrbWalker => &[E::OrbWalker],
        E::Shapes3 => &[E::Shapes4],
        _ => &[],
    }
}

/// The act's `generateExclusions()` (the dungeon subclass's override): Exordium's, TheCity's or
/// TheBeyond's table by `act` (1, 2, 3).
pub fn act_exclusions(act: i32, last: EncounterId) -> &'static [EncounterId] {
    match act {
        1 => exordium_exclusions(last),
        2 => the_city_exclusions(last),
        3 => the_beyond_exclusions(last),
        _ => panic!("generateExclusions of act {act} (TheEnding builds its lists without rolls)"),
    }
}

/// An act's monster-list pools (`ACTS[act - 1]`; J:dungeons/Exordium.java:101-149,
/// TheCity.java:84-127, TheBeyond.java:81-122): the raw lists `generateWeakEnemies`,
/// `generateStrongEnemies` and `generateElites` build, the weak count `generateMonsters` asks for
/// (3 in Exordium, 2 in TheCity and TheBeyond), and `initializeBoss`'s list before its shuffle.
/// [`Act1Lists`] is Act 1's view of the same table.
pub struct ActMonsterLists {
    pub weak_count: usize,
    pub weak: &'static [Weighted],
    pub strong: &'static [Weighted],
    pub elites: &'static [Weighted],
    pub bosses: &'static [EncounterId],
}

impl ActMonsterLists {
    /// From the generated tables: an act's four calls are weak, first strong, strong (12) and
    /// elites (10), in `generateMonsters` order. `act` is 1, 2 or 3 (TheEnding builds its lists
    /// without rolls).
    pub fn get(act: i32) -> ActMonsterLists {
        assert!((1..=3).contains(&act), "act {act} has no rolled lists");
        let a = &ACTS[(act - 1) as usize];
        let calls = a.monster_list_calls;
        assert!(
            calls.len() == 4
                && !calls[0].elites
                && !calls[0].first_strong
                && calls[1].first_strong
                && calls[1].count == 1
                && calls[2].count == 12
                && !calls[2].elites
                && calls[3].elites
                && calls[3].count == 10,
            "generated {} monster-list calls changed shape",
            a.dungeon_id
        );
        ActMonsterLists {
            weak_count: calls[0].count as usize,
            weak: calls[0].raw,
            strong: calls[2].raw,
            elites: calls[3].raw,
            bosses: a.bosses_unshuffled,
        }
    }
}

impl ContentMask {
    /// The validity problems of act `act`'s monster lists under this mask (DESIGN §7.8 "When a
    /// list cannot be filled"), in order: `populateMonsterList` rejects a repeat of the previous
    /// entry and, in a hallway list, of the one before it (J:dungeons/AbstractDungeon.java:
    /// 1113-1143), so the weak list needs as many allowed encounters as it rolls, up to 3 (3 in
    /// Exordium, 2 in TheCity and TheBeyond), the strong list 3 (it rolls 12) and the elite list 2
    /// (no two-back rule); and `populateFirstStrongEnemy` rerolls until a strong encounter outside
    /// the last weak entry's `generateExclusions()` comes up (:1104-1111), so every allowed weak
    /// encounter needs one. Act 1's are [`ContentMask::act1_problems`] (the same rules).
    pub fn act_problems(&self, act: i32) -> Vec<String> {
        let lists = ActMonsterLists::get(act);
        let allowed = |l: &[Weighted]| -> Vec<EncounterId> {
            l.iter()
                .map(|w| w.encounter)
                .filter(|&e| self.encounter(e))
                .collect()
        };
        let weak = allowed(lists.weak);
        let strong = allowed(lists.strong);
        let elites = allowed(lists.elites);
        let mut p = Vec::new();
        let need = lists.weak_count.min(3);
        if weak.len() < need {
            p.push(format!(
                "fewer than {need} allowed weak encounters ({})",
                weak.len()
            ));
        }
        if strong.len() < 3 {
            p.push(format!(
                "fewer than 3 allowed strong encounters ({})",
                strong.len()
            ));
        }
        if elites.len() < 2 {
            p.push(format!(
                "fewer than 2 allowed elite encounters ({})",
                elites.len()
            ));
        }
        for &w in &weak {
            let ex = act_exclusions(act, w);
            if strong.iter().all(|s| ex.contains(s)) {
                p.push(format!(
                    "no allowed strong encounter may follow weak \"{}\"",
                    w.java_id()
                ));
            }
        }
        p
    }

    /// TheEnding (Act 4, behind the final act; J:dungeons/TheEnding.java:161-195): its lists are
    /// fixed, not rolled, so the act is closed exactly when its one elite encounter or its one
    /// boss is masked off (the elite room's fight, or `setBoss`'s, would be content the mask
    /// refuses; the O9 filter would leave `bossList` empty). The oracle's `O9.actClosed(m, 4)`
    /// gives the same text.
    pub fn act4_closed(&self) -> Option<String> {
        let mut problems = Vec::new();
        if !self.encounter(EncounterId::ShieldAndSpear) {
            problems.push("the elite encounter \"Shield and Spear\" is not allowed".to_string());
        }
        if !self.encounter(EncounterId::TheHeart) {
            problems.push("no allowed boss encounter".to_string());
        }
        if problems.is_empty() {
            None
        } else {
            Some(format!(
                "masked bitset closes act 4: {}",
                problems.join("; ")
            ))
        }
    }

    /// Sensory Stone's pool rule (TheBeyond's event list; M5 track EB), checked with act 3: while
    /// the event's bit is on, each colorless rarity keeps 3 cards plus Question Card's one (while
    /// its bit is on). Its rewards are `getColorlessRewardCards` (J:events/beyond/
    /// SensoryStone.java:100-110, J:dungeons/AbstractDungeon.java:1482-1527): 3 cards plus Question
    /// Card's one (`changeNumberOfCardsInReward`), all possibly of one rarity, each redrawn while
    /// the reward holds it, which never ends on fewer. A RARE never turns into an UNCOMMON:
    /// `getColorlessCardFromPool`'s RARE case falls through to UNCOMMON's, which asks
    /// `getRandomCard(true, RARE)` again (J:dungeons/AbstractDungeon.java:1689-1705), so an empty
    /// rare pool gives null and the card is left out. Pool rule 4 (Act 1's,
    /// [`ContentMask::pool_problems`]) keeps 3 already. The message is O9.java's `actClosed`.
    fn sensory_stone_problems(&self) -> Vec<String> {
        let mut p = Vec::new();
        if !self.event(EventId::SensoryStone) {
            return p;
        }
        let need = 3 + usize::from(self.relic(RelicId::QuestionCard));
        for (r, name) in [
            (CardRarity::Uncommon, "uncommon"),
            (CardRarity::Rare, "rare"),
        ] {
            let n = pools::COLORLESS_CARD_POOL
                .iter()
                .filter(|&&c| self.card(c) && c.def().rarity == r)
                .count();
            if n < need {
                p.push(format!(
                    "fewer than {need} allowed {name} colorless cards ({n}) for Sensory Stone"
                ));
            }
        }
        p
    }

    /// Why act `act` cannot be built under this mask, or `None` (DESIGN §7.8: the act is
    /// **closed**, and reaching its dungeon constructor ends the episode UNIMPLEMENTED,
    /// `crate::dungeons::next_dungeon`): Act 1 is [`ContentMask::act1_closed`] (its monster lists,
    /// a boss, and the run's pool rules, checked before the run starts); Acts 2 and 3 are
    /// [`ContentMask::act_problems`] and `no allowed boss encounter` (the filtered `bossList` must
    /// keep a head for `setBoss`, J:dungeons/AbstractDungeon.java:264), and for Act 3 Sensory
    /// Stone's colorless pool rule (`ContentMask::sensory_stone_problems`). The message is
    /// `masked bitset closes act <n>: <problem>; …`, as the oracle's `O9.actClosed` writes it.
    pub fn act_closed(&self, act: i32) -> Option<String> {
        self.act_closed_for(act, PlayerClass::Ironclad)
    }

    /// [`ContentMask::act_closed`] for a run of `class` (Act 1's pool rules take the class).
    pub fn act_closed_for(&self, act: i32, class: PlayerClass) -> Option<String> {
        if act == 1 {
            return self.act1_closed_for(class);
        }
        if act == 4 {
            return self.act4_closed();
        }
        let mut problems = self.act_problems(act);
        if !ActMonsterLists::get(act)
            .bosses
            .iter()
            .any(|&b| self.encounter(b))
        {
            problems.push("no allowed boss encounter".to_string());
        }
        if act == 3 {
            problems.extend(self.sensory_stone_problems());
        }
        if problems.is_empty() {
            None
        } else {
            Some(format!(
                "masked bitset closes act {act}: {}",
                problems.join("; ")
            ))
        }
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard padded base64 (RFC 4648 §4).
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for k in 0..4 {
            if k <= chunk.len() {
                out.push(B64[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Strict standard padded base64: whole 4-character groups, `=` only as the final padding,
/// and the canonical encoding only (unused bits zero), so `encode(decode(s)) == s`.
pub fn base64_decode(s: &str) -> Result<Vec<u8>, String> {
    let s = s.as_bytes();
    if !s.len().is_multiple_of(4) {
        return Err(format!("base64 length {} is not a multiple of 4", s.len()));
    }
    let val = |c: u8| B64.iter().position(|&x| x == c).map(|v| v as u32);
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    for (gi, g) in s.chunks(4).enumerate() {
        let last = gi + 1 == s.len() / 4;
        let pad = g.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return Err("misplaced base64 padding".to_string());
        }
        let mut n = 0u32;
        for (k, &c) in g.iter().enumerate() {
            let v = if k >= 4 - pad {
                0
            } else {
                val(c).ok_or_else(|| format!("invalid base64 character {:?}", c as char))?
            };
            n = n << 6 | v;
        }
        let b = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        let keep = 3 - pad;
        if b[keep..].iter().any(|&x| x != 0) {
            return Err("non-canonical base64 (unused bits set)".to_string());
        }
        out.extend_from_slice(&b[..keep]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Stop;
    use crate::spec::{DeckEntry, RelicEntry, SpecRoom};

    #[test]
    fn layout_is_the_protocol_one() {
        // protocol.md §4.3.1: families in this order and size, LSB-first.
        let sizes: Vec<(&str, usize, usize)> = Family::ALL
            .iter()
            .map(|f| (f.name(), f.offset(), f.size()))
            .collect();
        assert_eq!(
            sizes,
            [
                ("cards", 0, 512),
                ("relics", 512, 256),
                ("potions", 768, 64),
                ("monsters", 832, 128),
                ("encounters", 960, 128),
                ("events", 1088, 128),
            ]
        );
        let mut m = ContentMask::empty();
        m.set(Family::Cards, 0, true); // Anger: byte 0, bit 0
        m.set(Family::Cards, 9, true); // byte 1, bit 1
        m.set(Family::Relics, 0, true); // bit 512: byte 64, bit 0
        m.set(Family::Events, EventId::COUNT - 1, true);
        let b = m.bytes();
        assert_eq!((b[0], b[1], b[64]), (1, 2, 1));
        let last = 1088 + EventId::COUNT - 1;
        assert_eq!(b[last / 8], 1 << (last % 8));
        assert_eq!(b.iter().map(|x| x.count_ones()).sum::<u32>(), 4);
        assert!(m.card(CardId::Anger) && m.card(CardId::ALL[9]) && !m.card(CardId::ALL[1]));
    }

    #[test]
    fn base64_is_standard_and_strict() {
        // RFC 4648 §10 vectors.
        for (raw, enc) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64_encode(raw.as_bytes()), enc);
            assert_eq!(base64_decode(enc).unwrap(), raw.as_bytes());
        }
        assert_eq!(base64_encode(&[0xfb, 0xff]), "+/8=");
        for bad in [
            "Zg=", "Zg", "Z===", "Zh==", "Zm9=", "Zg==Zg==", "Zm-v", "Zm9v\n",
        ] {
            assert!(base64_decode(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn masks_round_trip_and_reserved_bits_are_refused() {
        let all = ContentMask::all();
        let s = all.to_base64();
        assert_eq!(s.len(), BASE64_LEN);
        assert!(s.ends_with('='));
        assert_eq!(ContentMask::from_base64(&s).unwrap(), all);
        let imp = ContentMask::implemented();
        assert_eq!(ContentMask::from_base64(&imp.to_base64()).unwrap(), imp);
        assert_eq!(
            ContentMask::from_content(&imp.to_content()).unwrap(),
            Some(imp.clone())
        );
        assert_eq!(ContentMask::from_content(&Content::Exact).unwrap(), None);
        let empty = ContentMask::empty().to_base64();
        // 152 = 50 × 3 + 2: one padding character.
        assert_eq!(empty, format!("{}=", "A".repeat(203)));

        // A reserved bit (the first unallocated card: index 133 before the multi-character port
        // appended the other characters' cards, 372 since) is refused.
        let mut bytes = *all.bytes();
        let bit = CardId::COUNT;
        assert_eq!(bit, 372);
        bytes[bit / 8] |= 1 << (bit % 8);
        let e = ContentMask::from_bytes(&bytes).unwrap_err();
        assert!(e.0.contains("reserved bit set (cards index 372"), "{e}");
        assert!(ContentMask::from_base64(&base64_encode(&bytes)).is_err());
        // Wrong lengths.
        assert!(ContentMask::from_base64(&base64_encode(&[0; 151])).is_err());
        assert!(ContentMask::from_base64("").is_err());
    }

    #[test]
    fn reserved_bits_are_refused_in_every_family() {
        // protocol.md §4.3.1: every family's bits past its allocated ids, not only the cards'.
        let mut checked = 0;
        for f in Family::ALL {
            for i in [f.count(), f.size() - 1] {
                if i < f.count() {
                    continue;
                }
                let mut bytes = *ContentMask::all().bytes();
                let bit = f.offset() + i;
                bytes[bit / 8] |= 1 << (bit % 8);
                let e = ContentMask::from_bytes(&bytes).unwrap_err();
                let want = format!("reserved bit set ({} index {i}; ", f.name());
                assert!(e.0.contains(&want), "{e} (want {want})");
                assert!(ContentMask::from_base64(&base64_encode(&bytes)).is_err());
                checked += 1;
            }
        }
        // Every family has reserved bits today (ids.lock allocates more than it uses).
        assert_eq!(checked, 2 * Family::ALL.len());
    }

    #[test]
    fn refusals_name_the_first_off_id() {
        // new_run rule 1: two off ids in one family name the one with the lower index.
        for f in [
            Family::Relics,
            Family::Potions,
            Family::Monsters,
            Family::Events,
        ] {
            let mut m = ContentMask::all();
            m.set(f, f.count() - 1, false);
            m.set(f, 1, false);
            let msg = m.new_run_refusal().unwrap();
            let want = format!("({} \"{}\" is off)", f.noun(), f.java_id(1).unwrap());
            assert!(msg.ends_with(&want), "{msg} (want {want})");
        }
        // Across families, the first family in bitset order.
        let mut m = ContentMask::all();
        m.set(Family::Events, 0, false);
        m.set(Family::Potions, 2, false);
        m.set(Family::Relics, 5, false);
        assert!(
            m.new_run_refusal()
                .unwrap()
                .starts_with("O9 filtering of relics arrives at M3")
        );
        // scenario: the first off deck card in deck order (Bash is listed after Strike_R).
        let s = spec(EncounterId::Cultist);
        let mut m = ContentMask::all();
        m.set(Family::Cards, CardId::Bash.index(), false);
        m.set(Family::Cards, CardId::StrikeR.index(), false);
        assert_eq!(
            m.spec_refusal(&s).unwrap(),
            "masked content: card \"Strike_R\" is off"
        );
        let mut s2 = s.clone();
        s2.deck.reverse();
        assert_eq!(
            m.spec_refusal(&s2).unwrap(),
            "masked content: card \"Bash\" is off"
        );
        // Two relics: the first in spec order.
        let mut s3 = s.clone();
        s3.relics.push(RelicEntry {
            id: RelicId::ALL[0],
            counter: None,
            used_up: None,
            grayscale: None,
            card: None,
        });
        let mut m = ContentMask::all();
        m.set(Family::Relics, RelicId::ALL[0].index(), false);
        m.set(Family::Relics, RelicId::BurningBlood.index(), false);
        assert_eq!(
            m.spec_refusal(&s3).unwrap(),
            "masked content: relic \"Burning Blood\" is off"
        );
        // Two potions: the first slot.
        let mut s4 = s.clone();
        s4.potions = vec![Some(PotionId::ALL[3]), Some(PotionId::ALL[0])];
        let mut m = ContentMask::all();
        m.set(Family::Potions, 0, false);
        m.set(Family::Potions, 3, false);
        assert_eq!(
            m.spec_refusal(&s4).unwrap(),
            format!(
                "masked content: potion \"{}\" is off",
                PotionId::ALL[3].java_id()
            )
        );
    }

    #[test]
    #[should_panic(expected = "reserved")]
    fn setting_a_reserved_bit_panics() {
        ContentMask::empty().set(Family::Potions, PotionId::COUNT, true);
    }

    #[test]
    fn implemented_follows_the_ported_consts() {
        let m = ContentMask::implemented();
        for c in CardId::ALL {
            assert_eq!(m.card(c), abstract_card::is_implemented(c), "{c:?}");
        }
        for r in RelicId::ALL {
            // R-SHARD: Prismatic Shard is allowed, never ported.
            let shard = r == RelicId::PrismaticShard;
            assert_eq!(m.relic(r), relics::is_implemented(r) || shard, "{r:?}");
            assert!(!shard || !relics::is_implemented(r));
        }
        for x in MonsterId::ALL {
            assert_eq!(m.monster(x), monsters::is_implemented(x), "{x:?}");
        }
        for e in EncounterId::ALL {
            assert_eq!(m.encounter(e), monster_helper::is_implemented(e), "{e:?}");
        }
        for p in PotionId::ALL {
            assert_eq!(m.potion(p), potions::is_implemented(p), "{p:?}");
        }
        for e in EventId::ALL {
            assert_eq!(m.event(e), crate::events::is_implemented(e), "{e:?}");
        }
        // M3 track D's events are in it, M5's as they were ported, and Act 4's SpireHeart (A4-K).
        assert!(m.event(EventId::Neow) && m.event(EventId::BigFish) && m.event(EventId::Lab));
        assert!(
            m.event(EventId::Designer)
                && m.event(EventId::TheJoust)
                && m.event(EventId::SpireHeart)
        );
        // M0 content is in it.
        assert!(m.card(CardId::StrikeR) && m.card(CardId::Bash) && m.relic(RelicId::BurningBlood));
        assert!(m.encounter(EncounterId::Cultist) && m.encounter(EncounterId::JawWormHorde));
        // Act 4's encounters are (A4-M); `Mysterious Sphere`, a key no list builds, never is.
        assert!(m.monster(MonsterId::Cultist) && m.encounter(EncounterId::ShieldAndSpear));
        assert!(m.encounter(EncounterId::TheHeart) && !m.encounter(EncounterId::MysteriousSphere));
    }

    fn spec(encounter: EncounterId) -> CombatSpec {
        CombatSpec {
            seed: 7,
            act: 1,
            floor: 1,
            room: SpecRoom::Monster,
            encounter,
            hp: 80,
            max_hp: 80,
            gold: 99,
            energy_master: 3,
            master_hand_size: 5,
            deck: vec![
                DeckEntry {
                    id: CardId::StrikeR,
                    upgrades: 0,
                    misc: 0,
                },
                DeckEntry {
                    id: CardId::Bash,
                    upgrades: 1,
                    misc: 0,
                },
            ],
            relics: vec![RelicEntry {
                id: RelicId::BurningBlood,
                counter: None,
                used_up: None,
                grayscale: None,
                card: None,
            }],
            potion_slots: 2,
            potions: vec![None, Some(PotionId::ALL[0])],
            rng_counters: [0; 7],
            card_blizz_randomizer: 5,
            blizzard_potion_mod: 0,
            ascension: 0,
            stop: Stop::CombatEnd,
            node: None,
            survival: false,
            final_act: None,
            character: crate::generated::enums::PlayerClass::Ironclad,
        }
    }

    #[test]
    fn scenario_refusals_name_the_first_off_content() {
        let s = spec(EncounterId::Cultist);
        let mut m = ContentMask::all();
        assert_eq!(m.spec_refusal(&s), None);
        m.set(Family::Potions, 0, false);
        let p0 = PotionId::ALL[0].java_id();
        assert_eq!(
            m.spec_refusal(&s),
            Some(format!("masked content: potion \"{p0}\" is off"))
        );
        m.set(Family::Relics, RelicId::BurningBlood.index(), false);
        assert_eq!(
            m.spec_refusal(&s).unwrap(),
            "masked content: relic \"Burning Blood\" is off"
        );
        m.set(Family::Cards, CardId::Bash.index(), false);
        assert_eq!(
            m.spec_refusal(&s).unwrap(),
            "masked content: card \"Bash\" is off"
        );
        m.set(Family::Encounters, EncounterId::Cultist.index(), false);
        assert_eq!(
            m.spec_refusal(&s).unwrap(),
            "masked content: encounter \"Cultist\" is off"
        );
        // Only the spec's content matters (not monsters, events, or other encounters).
        let mut m = ContentMask::all();
        for x in MonsterId::ALL {
            m.set(Family::Monsters, x.index(), false);
        }
        m.set(Family::Encounters, EncounterId::JawWorm.index(), false);
        assert_eq!(m.spec_refusal(&s), None);
        // The implemented mask accepts M0 specs without potions.
        let mut s = spec(EncounterId::JawWorm);
        s.potions = vec![None, None];
        assert_eq!(ContentMask::implemented().spec_refusal(&s), None);
    }

    #[test]
    fn act1_lists_are_exordiums() {
        use EncounterId as E;
        let l = Act1Lists::get();
        let ids = |ws: &[Weighted]| ws.iter().map(|w| w.encounter).collect::<Vec<_>>();
        assert_eq!(
            ids(l.weak),
            [E::Cultist, E::JawWorm, E::Louse2, E::SmallSlimes]
        );
        assert_eq!(
            ids(l.strong),
            [
                E::BlueSlaver,
                E::GremlinGang,
                E::Looter,
                E::LargeSlime,
                E::LotsOfSlimes,
                E::ExordiumThugs,
                E::ExordiumWildlife,
                E::RedSlaver,
                E::Louse3,
                E::FungiBeasts2
            ]
        );
        assert_eq!(ids(l.elites), [E::GremlinNob, E::Lagavulin, E::Sentries3]);
        // The honoured bits never appear in another act's rolled lists, so an Act-1 filter
        // cannot touch Acts 2-4 (the M1 guarantee).
        for act in &ACTS[1..] {
            for call in act.monster_list_calls {
                for w in call.raw {
                    assert!(!l.filterable(w.encounter), "{} {w:?}", act.dungeon_id);
                }
            }
        }
    }

    #[test]
    fn new_run_honours_only_act1_encounter_bits() {
        use EncounterId as E;
        let all = ContentMask::all();
        assert_eq!(all.new_run_refusal(), None);
        // The plan's T1 bitset: valid.
        let mut t1 = all.clone();
        for e in [E::GremlinGang, E::Looter, E::LargeSlime, E::ExordiumThugs] {
            t1.set(Family::Encounters, e.index(), false);
        }
        assert_eq!(t1.new_run_refusal(), None);
        // Anything outside the Act-1 lists: the first off id of the first family.
        let mut m = all.clone();
        m.set(Family::Events, 3, false);
        m.set(Family::Relics, RelicId::BurningBlood.index(), false);
        assert_eq!(
            m.new_run_refusal().unwrap(),
            "O9 filtering of relics arrives at M3 (relic \"Burning Blood\" is off)"
        );
        let mut m = all.clone();
        m.set(Family::Encounters, E::Hexaghost.index(), false);
        assert_eq!(
            m.new_run_refusal().unwrap(),
            "O9 filtering of encounters outside Act 1's hallway and elite lists arrives at M3 \
             (encounter \"Hexaghost\" is off)"
        );
        let mut m = all.clone();
        m.set(Family::Cards, 0, false);
        assert_eq!(
            m.new_run_refusal().unwrap(),
            "O9 filtering of cards arrives at M3 (card \"Anger\" is off)"
        );
        // The implemented mask has no events, so new_run refuses it in M1.
        assert!(
            ContentMask::implemented()
                .new_run_refusal()
                .unwrap()
                .starts_with("O9 filtering of ")
        );
    }

    /// An act-bounded run (M3) is refused only when the mask cannot build Act 1: every family
    /// is filtered at its constructor point; `stop = "none"` keeps M1's rule.
    /// The pool rules (`pool_problems`): the full and the implemented masks pass; each rule
    /// names its pool, in order, inside `act1_closed`'s message (the oracle's `O9.poolProblems`
    /// writes the same, o9-check T5.6).
    /// The pool rules take the run's class (the audit's A12, S10): a mask that turns off the
    /// green commons closes a Silent's Act 1 and leaves an Ironclad's open, and the red commons
    /// the other way round; `pool_problems` is the Ironclad's.
    #[test]
    fn pool_rules_judge_the_runs_class() {
        let off = |pool: &[CardId]| {
            let mut m = ContentMask::all();
            for &c in pool {
                m.set(Family::Cards, c.index(), false);
            }
            m
        };
        let green = off(PlayerClass::TheSilent.pools().common_card_pool);
        assert!(green.pool_problems().is_empty());
        assert!(green.pool_problems_for(PlayerClass::Ironclad).is_empty());
        let p = green.pool_problems_for(PlayerClass::TheSilent);
        assert_eq!(p[0], "fewer than 4 allowed common cards (0)");
        assert!(green.act1_closed_for(PlayerClass::TheSilent).is_some());
        assert!(green.act1_closed().is_none());
        let red = off(pools::COMMON_CARD_POOL);
        assert_eq!(
            red.pool_problems(),
            red.pool_problems_for(PlayerClass::Ironclad)
        );
        assert!(!red.pool_problems().is_empty());
        for c in [
            PlayerClass::TheSilent,
            PlayerClass::Defect,
            PlayerClass::Watcher,
        ] {
            assert!(red.pool_problems_for(c).is_empty(), "{c:?}");
            assert!(ContentMask::all().pool_problems_for(c).is_empty(), "{c:?}");
        }
        // The potions: the Watcher's class potions off close only the Watcher's rare rule.
        let mut m = ContentMask::all();
        for &q in PlayerClass::Watcher.pools().potion_pool {
            if q.def().rarity == PotionRarity::Rare {
                m.set(Family::Potions, q.index(), false);
            }
        }
        assert!(
            m.pool_problems_for(PlayerClass::Watcher)
                .contains(&"no allowed rare potion".to_string())
        );
    }

    #[test]
    fn pool_rules_name_the_pool_that_would_hang() {
        assert!(ContentMask::all().pool_problems().is_empty());
        assert!(ContentMask::implemented().pool_problems().is_empty());
        let without = |pred: &dyn Fn(PotionId) -> bool| {
            let mut m = ContentMask::all();
            for &q in pools::POTION_POOL {
                if pred(q) {
                    m.set(Family::Potions, q.index(), false);
                }
            }
            m
        };
        let m = without(&|q| q.def().rarity == PotionRarity::Common);
        assert_eq!(
            m.act1_closed().unwrap(),
            "masked bitset closes act 1: no allowed common potion"
        );
        let m = without(&|q| q.def().rarity == PotionRarity::Rare && q != PotionId::FruitJuice);
        assert_eq!(
            m.act1_closed().unwrap(),
            "masked bitset closes act 1: no allowed rare potion but Fruit Juice"
        );
        let m = without(&|_| true);
        assert_eq!(
            m.pool_problems(),
            [
                "no allowed common potion",
                "no allowed uncommon potion",
                "no allowed rare potion"
            ]
        );
        // Three commons (two attacks, one skill): too few for a reward with Question Card,
        // enough without it; the merchant's second skill is missing either way.
        let attacks: Vec<CardId> = pools::COMMON_CARD_POOL
            .iter()
            .copied()
            .filter(|c| c.def().card_type == CardType::Attack)
            .take(2)
            .collect();
        let skill = pools::COMMON_CARD_POOL
            .iter()
            .copied()
            .find(|c| c.def().card_type == CardType::Skill)
            .unwrap();
        let mut m = ContentMask::all();
        for &c in pools::COMMON_CARD_POOL {
            if !attacks.contains(&c) && c != skill {
                m.set(Family::Cards, c.index(), false);
            }
        }
        assert_eq!(
            m.pool_problems(),
            [
                "fewer than 4 allowed common cards (3)",
                "fewer than 2 allowed common skills (1)"
            ]
        );
        m.set(Family::Relics, RelicId::QuestionCard.index(), false);
        assert_eq!(
            m.pool_problems(),
            ["fewer than 2 allowed common skills (1)"]
        );
        // Colorless uncommons, powers, events.
        let mut m = ContentMask::all();
        for &c in pools::COLORLESS_CARD_POOL {
            if c.def().rarity == CardRarity::Uncommon {
                m.set(Family::Cards, c.index(), false);
            }
        }
        assert_eq!(
            m.pool_problems(),
            ["fewer than 3 allowed uncommon colorless cards (0)"]
        );
        let mut m = ContentMask::all();
        for pool in [pools::UNCOMMON_CARD_POOL, pools::RARE_CARD_POOL] {
            for &c in pool {
                if c.def().card_type == CardType::Power {
                    m.set(Family::Cards, c.index(), false);
                }
            }
        }
        assert_eq!(
            m.pool_problems(),
            [
                "no allowed uncommon or rare power",
                "fewer than 3 allowed non-healing powers (0)"
            ]
        );
        let mut m = ContentMask::all();
        for e in ACT1_ALWAYS_ELIGIBLE_SHRINE_SIDE {
            m.set(Family::Events, e.index(), false);
        }
        assert_eq!(
            m.run_refusal(Stop::ActEnd).unwrap(),
            "masked bitset closes act 1: no allowed Act 1 shrine or always-eligible one-time event"
        );
        // Since M5 a stop = "none" run takes the same rule; `dump lists` keeps M1's (the first
        // off id is named instead).
        assert_eq!(m.run_refusal(Stop::Never), m.run_refusal(Stop::ActEnd));
        assert!(
            m.new_run_refusal()
                .unwrap()
                .starts_with("O9 filtering of events")
        );
    }

    #[test]
    fn act_bounded_runs_honour_every_family() {
        use crate::game::Stop;
        use EncounterId as E;
        let mut m = ContentMask::all();
        m.set(Family::Events, 3, false);
        m.set(Family::Relics, RelicId::BurningBlood.index(), false);
        m.set(Family::Cards, 0, false);
        m.set(Family::Monsters, 1, false);
        m.set(Family::Encounters, E::Hexaghost.index(), false);
        // Every stop since M5 (`none`'s later acts are checked at their transitions).
        for stop in [Stop::ActEnd, Stop::CombatEnd, Stop::Never] {
            assert_eq!(m.run_refusal(stop), None);
        }
        assert!(m.new_run_refusal().is_some());
        // The implemented mask builds Act 1 (since the events landed).
        assert_eq!(ContentMask::implemented().run_refusal(Stop::ActEnd), None);
        // A mask with no boss: rule 2 names it (the filtered bossList needs a head).
        let mut m = ContentMask::all();
        for b in [E::Hexaghost, E::SlimeBoss, E::TheGuardian] {
            m.set(Family::Encounters, b.index(), false);
        }
        assert_eq!(
            m.run_refusal(Stop::ActEnd).unwrap(),
            "masked bitset closes act 1: no allowed boss encounter"
        );
        assert_eq!(m.run_refusal(Stop::ActEnd), m.act1_closed());
        // The Act-1 validity, as for stop = "none".
        let mut m = ContentMask::all();
        m.set(Family::Encounters, E::Lagavulin.index(), false);
        m.set(Family::Encounters, E::Sentries3.index(), false);
        assert_eq!(
            m.run_refusal(Stop::ActEnd).unwrap(),
            "masked bitset closes act 1: fewer than 2 allowed elite encounters (1)"
        );
    }

    #[test]
    fn act1_validity_follows_populate_monster_list() {
        use EncounterId as E;
        let off = |es: &[E]| {
            let mut m = ContentMask::all();
            for e in es {
                m.set(Family::Encounters, e.index(), false);
            }
            m
        };
        // One elite left.
        assert_eq!(
            off(&[E::Lagavulin, E::Sentries3])
                .new_run_refusal()
                .unwrap(),
            "masked bitset closes act 1: fewer than 2 allowed elite encounters (1)"
        );
        assert_eq!(off(&[E::Lagavulin]).new_run_refusal(), None);
        // Two weak left.
        assert_eq!(
            off(&[E::Cultist, E::JawWorm]).new_run_refusal().unwrap(),
            "masked bitset closes act 1: fewer than 3 allowed weak encounters (2)"
        );
        // Two strong left, both excluded after Small Slimes: two problems.
        let strong_but = |keep: &[E]| {
            let v: Vec<E> = Act1Lists::get()
                .strong
                .iter()
                .map(|w| w.encounter)
                .filter(|e| !keep.contains(e))
                .collect();
            off(&v)
        };
        assert_eq!(
            strong_but(&[E::LargeSlime, E::LotsOfSlimes])
                .new_run_refusal()
                .unwrap(),
            "masked bitset closes act 1: fewer than 3 allowed strong encounters (2); no \
             allowed strong encounter may follow weak \"Small Slimes\""
        );
        // With 3 strong encounters no weak one can be stuck: each excludes at most 2.
        assert_eq!(
            strong_but(&[E::LargeSlime, E::LotsOfSlimes, E::Louse3]).new_run_refusal(),
            None
        );
        // Without weak Small Slimes the exclusion problem goes (2 Louse excludes only 3 Louse);
        // two strong encounters are still too few.
        let mut m = strong_but(&[E::LargeSlime, E::LotsOfSlimes]);
        m.set(Family::Encounters, E::SmallSlimes.index(), false);
        assert_eq!(
            m.act1_problems(),
            ["fewer than 3 allowed strong encounters (2)"]
        );
        // Only 3 Louse and one other strong encounter: stuck after 2 Louse, not after the others.
        let m = strong_but(&[E::Louse3, E::BlueSlaver]);
        assert_eq!(
            m.act1_problems(),
            ["fewer than 3 allowed strong encounters (2)"]
        );
        let m = strong_but(&[E::Louse3]);
        assert_eq!(
            m.act1_problems(),
            [
                "fewer than 3 allowed strong encounters (1)",
                "no allowed strong encounter may follow weak \"2 Louse\""
            ]
        );
    }

    /// `Exordium.generateExclusions()` as a table (J:dungeons/Exordium.java:152-172: the
    /// `"Looter"` case falls through to `break`; Cultist and Jaw Worm add nothing).
    #[test]
    fn exordium_exclusions_are_javas_switch() {
        use EncounterId as E;
        assert_eq!(exordium_exclusions(E::Looter), [E::ExordiumThugs]);
        assert_eq!(
            exordium_exclusions(E::BlueSlaver),
            [E::RedSlaver, E::ExordiumThugs]
        );
        assert_eq!(exordium_exclusions(E::Louse2), [E::Louse3]);
        assert_eq!(
            exordium_exclusions(E::SmallSlimes),
            [E::LargeSlime, E::LotsOfSlimes]
        );
        for e in EncounterId::ALL {
            if ![E::Looter, E::BlueSlaver, E::Louse2, E::SmallSlimes].contains(&e) {
                assert_eq!(exordium_exclusions(e), [], "{e:?}");
            }
        }
    }

    /// `TheCity.generateExclusions()` and `TheBeyond.generateExclusions()` as tables
    /// (J:dungeons/TheCity.java:129-145, TheBeyond.java:124-139); `act_exclusions` dispatches
    /// by act.
    #[test]
    fn later_act_exclusions_are_javas_switches() {
        use EncounterId as E;
        assert_eq!(
            the_city_exclusions(E::SphericGuardian),
            [E::SentryAndSphere]
        );
        assert_eq!(the_city_exclusions(E::Byrds3), [E::ChosenAndByrds]);
        assert_eq!(
            the_city_exclusions(E::Chosen),
            [E::ChosenAndByrds, E::CultistAndChosen]
        );
        assert_eq!(the_beyond_exclusions(E::Darklings3), [E::Darklings3]);
        assert_eq!(the_beyond_exclusions(E::OrbWalker), [E::OrbWalker]);
        assert_eq!(the_beyond_exclusions(E::Shapes3), [E::Shapes4]);
        for e in EncounterId::ALL {
            if ![E::SphericGuardian, E::Byrds3, E::Chosen].contains(&e) {
                assert_eq!(the_city_exclusions(e), [], "{e:?}");
            }
            if ![E::Darklings3, E::OrbWalker, E::Shapes3].contains(&e) {
                assert_eq!(the_beyond_exclusions(e), [], "{e:?}");
            }
            assert_eq!(act_exclusions(1, e), exordium_exclusions(e));
            assert_eq!(act_exclusions(2, e), the_city_exclusions(e));
            assert_eq!(act_exclusions(3, e), the_beyond_exclusions(e));
        }
    }

    /// The per-act lists are the generated tables' (Act 1's agree with `Act1Lists`), and the
    /// later acts' closed checks (DESIGN §7.8) follow `populateMonsterList`: 2 weak (they roll
    /// 2), 3 strong, 2 elites, a strong one after every weak one, a boss. Act 1's check is
    /// `act1_closed` (with the run's pool rules).
    #[test]
    fn later_acts_close_on_their_own_lists() {
        use EncounterId as E;
        let a1 = ActMonsterLists::get(1);
        let l = Act1Lists::get();
        assert_eq!((a1.weak_count, a1.weak, a1.strong), (3, l.weak, l.strong));
        assert_eq!((a1.elites, a1.bosses), (l.elites, l.bosses));
        for act in [2, 3] {
            let a = ActMonsterLists::get(act);
            assert_eq!(a.weak_count, 2);
            assert_eq!(a.bosses, ACTS[(act - 1) as usize].bosses_unshuffled);
            assert!(ContentMask::all().act_closed(act).is_none());
        }
        assert_eq!(
            ContentMask::all().act_closed(1),
            ContentMask::all().act1_closed()
        );
        let off = |es: &[E]| {
            let mut m = ContentMask::all();
            for e in es {
                m.set(Family::Encounters, e.index(), false);
            }
            m
        };
        // Two weak encounters suffice in TheCity (it rolls 2), one does not.
        let m = off(&[E::SphericGuardian, E::Chosen, E::ShellParasite]);
        assert_eq!(m.act_closed(2), None);
        let m = off(&[E::SphericGuardian, E::Chosen, E::ShellParasite, E::Byrds3]);
        assert_eq!(
            m.act_closed(2).unwrap(),
            "masked bitset closes act 2: fewer than 2 allowed weak encounters (1)"
        );
        // Only Chosen and Byrds and Cultist and Chosen left after Chosen: stuck there.
        let strong_but = |act: i32, keep: &[E], also: &[E]| {
            let mut v: Vec<E> = ActMonsterLists::get(act)
                .strong
                .iter()
                .map(|w| w.encounter)
                .filter(|e| !keep.contains(e))
                .collect();
            v.extend_from_slice(also);
            off(&v)
        };
        assert_eq!(
            strong_but(2, &[E::ChosenAndByrds, E::CultistAndChosen], &[])
                .act_closed(2)
                .unwrap(),
            "masked bitset closes act 2: fewer than 3 allowed strong encounters (2); no \
             allowed strong encounter may follow weak \"Chosen\""
        );
        // TheBeyond: 3 Darklings excludes itself, so a strong list of 3 Darklings alone is stuck
        // after a weak 3 Darklings (and too short).
        assert_eq!(
            strong_but(3, &[E::Darklings3], &[]).act_problems(3),
            [
                "fewer than 3 allowed strong encounters (1)",
                "no allowed strong encounter may follow weak \"3 Darklings\""
            ]
        );
        assert_eq!(
            off(&[
                E::GiantHead,
                E::Nemesis,
                E::AwakenedOne,
                E::TimeEater,
                E::DonuAndDeca
            ])
            .act_closed(3)
            .unwrap(),
            "masked bitset closes act 3: fewer than 2 allowed elite encounters (1); no allowed \
             boss encounter"
        );
    }

    /// An act start's mask refusal covers every act up to the spec's, Act 1 first (M5 track D;
    /// the oracle's `O9.checkScenario`, the same texts: the jar's answers to these four specs).
    #[test]
    fn act_starts_refuse_a_mask_closing_any_act_up_to_theirs() {
        use crate::game::Stop;
        use EncounterId as E;
        let off = |es: &[E]| {
            let mut m = ContentMask::all();
            for e in es {
                m.set(Family::Encounters, e.index(), false);
            }
            m
        };
        let city_weak = off(&[
            E::SphericGuardian,
            E::Chosen,
            E::ShellParasite,
            E::Byrds3,
            E::Thieves2,
        ]);
        let beyond_bosses = off(&[E::AwakenedOne, E::TimeEater, E::DonuAndDeca]);
        let mut s = spec(E::Cultist);
        s.stop = Stop::ActEnd;
        s.node = Some((0, 0));
        s.act = 2;
        s.floor = 18;
        assert_eq!(
            city_weak.spec_refusal(&s).unwrap(),
            "masked bitset closes act 2: fewer than 2 allowed weak encounters (0)"
        );
        assert_eq!(beyond_bosses.spec_refusal(&s), None);
        s.act = 3;
        s.floor = 35;
        assert_eq!(
            beyond_bosses.spec_refusal(&s).unwrap(),
            "masked bitset closes act 3: no allowed boss encounter"
        );
        assert_eq!(
            city_weak.spec_refusal(&s).unwrap(),
            "masked bitset closes act 2: fewer than 2 allowed weak encounters (0)"
        );
        // A combat scenario and a stop = "none" new_run are not refused for a later act.
        s.stop = Stop::CombatEnd;
        s.node = None;
        assert_eq!(city_weak.spec_refusal(&s), None);
        assert_eq!(city_weak.run_refusal(Stop::Never), None);
    }

    /// Sensory Stone's pool rule (M5 track EB; the oracle's `O9.actClosed`, the same texts: the
    /// jar's answers to these specs): an act start at Act 3 under a mask keeping 3 colorless cards
    /// of a rarity is refused while Sensory Stone and Question Card are both allowed (its rewards
    /// draw 4 different cards, possibly of one rarity), and not otherwise, nor at Act 2.
    #[test]
    fn sensory_stone_needs_four_colorless_cards_per_rarity_with_question_card() {
        let keep3 = |r: CardRarity| {
            let mut m = ContentMask::all();
            let mut kept = 0;
            for &c in pools::COLORLESS_CARD_POOL {
                if c.def().rarity == r {
                    if kept < 3 {
                        kept += 1;
                    } else {
                        m.set(Family::Cards, c.index(), false);
                    }
                }
            }
            m
        };
        let mut s = spec(EncounterId::Cultist);
        s.stop = Stop::ActEnd;
        s.node = Some((0, 0));
        s.act = 3;
        s.floor = 35;
        let uncommon = keep3(CardRarity::Uncommon);
        assert_eq!(
            uncommon.spec_refusal(&s).unwrap(),
            "masked bitset closes act 3: fewer than 4 allowed uncommon colorless cards (3) for \
             Sensory Stone"
        );
        let rare = keep3(CardRarity::Rare);
        assert_eq!(
            rare.spec_refusal(&s).unwrap(),
            "masked bitset closes act 3: fewer than 4 allowed rare colorless cards (3) for \
             Sensory Stone"
        );
        let mut no_card = uncommon.clone();
        no_card.set(Family::Relics, RelicId::QuestionCard.index(), false);
        assert_eq!(no_card.spec_refusal(&s), None);
        let mut no_stone = uncommon.clone();
        no_stone.set(Family::Events, EventId::SensoryStone.index(), false);
        assert_eq!(no_stone.spec_refusal(&s), None);
        s.act = 2;
        s.floor = 18;
        assert_eq!(uncommon.spec_refusal(&s), None);
    }
}
