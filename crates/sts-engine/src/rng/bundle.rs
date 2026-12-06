//! Java: com/megacrit/cardcrawl/dungeons/AbstractDungeon.java — the 13 static `Random` streams
//! (:125-137), `cardBlizzRandomizer`, plus `AbstractRoom.blizzardPotionMod`
//! (J:rooms/AbstractRoom.java:80) and the R-COURIER stream of DESIGN §4.12.

use super::StsRandom;

/// One of the 13 `AbstractDungeon` streams, in declaration order (J:dungeons/AbstractDungeon.java:
/// 125-137). The Java field name is the stream's label in traces and dumps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stream {
    MonsterRng,
    MapRng,
    EventRng,
    MerchantRng,
    CardRng,
    TreasureRng,
    RelicRng,
    PotionRng,
    MonsterHpRng,
    AiRng,
    ShuffleRng,
    CardRandomRng,
    MiscRng,
    /// `NeowEvent.rng` (J:neow/NeowEvent.java:49, `new Random(Settings.seed)` in `blessing()`):
    /// not one of the 13 `AbstractDungeon` statics (not in [`Stream::ALL`]; traces.md §3.3 rule
    /// 2, label `neowRng`). Drawing on it while it is null is a Java NPE, so [`RngBundle::get`]
    /// panics then.
    NeowRng,
}

impl Stream {
    pub const ALL: [Stream; 13] = [
        Stream::MonsterRng,
        Stream::MapRng,
        Stream::EventRng,
        Stream::MerchantRng,
        Stream::CardRng,
        Stream::TreasureRng,
        Stream::RelicRng,
        Stream::PotionRng,
        Stream::MonsterHpRng,
        Stream::AiRng,
        Stream::ShuffleRng,
        Stream::CardRandomRng,
        Stream::MiscRng,
    ];

    /// The Java field name (`AbstractDungeon.aiRng`, ...).
    pub const fn java_name(self) -> &'static str {
        match self {
            Stream::MonsterRng => "monsterRng",
            Stream::MapRng => "mapRng",
            Stream::EventRng => "eventRng",
            Stream::MerchantRng => "merchantRng",
            Stream::CardRng => "cardRng",
            Stream::TreasureRng => "treasureRng",
            Stream::RelicRng => "relicRng",
            Stream::PotionRng => "potionRng",
            Stream::MonsterHpRng => "monsterHpRng",
            Stream::AiRng => "aiRng",
            Stream::ShuffleRng => "shuffleRng",
            Stream::CardRandomRng => "cardRandomRng",
            Stream::MiscRng => "miscRng",
            Stream::NeowRng => "neowRng",
        }
    }
}

/// Every seeded generator of a run (DESIGN §5 `RngBundle`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RngBundle {
    // run-level (new Random(seed) in generateSeeds, restored by loadSeeds)
    pub monster: StsRandom,
    pub event: StsRandom,
    pub merchant: StsRandom,
    pub card: StsRandom,
    pub treasure: StsRandom,
    pub relic: StsRandom,
    pub potion: StsRandom,
    // per floor: seed + floorNum in nextRoomTransition (J:dungeons/AbstractDungeon.java:1864-1868)
    pub monster_hp: StsRandom,
    pub ai: StsRandom,
    pub shuffle: StsRandom,
    pub card_random: StsRandom,
    pub misc: StsRandom,
    // per act
    pub map: StsRandom,
    /// `AbstractDungeon.cardBlizzRandomizer` (rarity pity offset).
    pub card_blizz_randomizer: i32,
    /// `AbstractRoom.blizzardPotionMod` (a static of the room class).
    pub blizzard_potion_mod: i32,
    /// R-COURIER only (DESIGN §4.12): `(seed + floor) ^ 0x5EED_C0DE`, reseeded per floor. Not in
    /// canonical format 1.
    pub logic_unseeded: StsRandom,
    /// `NeowEvent.rng` (J:neow/NeowEvent.java:49): a static that is `null` until Neow's
    /// `blessing()` sets it to `new Random(Settings.seed)` (:379), so `None` in every combat
    /// scenario and before the first Neow dialog. Canonical format 2 dumps it as `rng.neowRng`
    /// (`null` while `None`). Owner: track D (M3 plan "Shared interfaces"); D's version wins at
    /// rebase as long as it keeps the null state.
    pub neow: Option<StsRandom>,
}

impl RngBundle {
    /// Every stream `new Random(seed)`: the state right after `generateSeeds`.
    pub fn new(seed: i64) -> Self {
        let r = StsRandom::new(seed);
        RngBundle {
            monster: r,
            event: r,
            merchant: r,
            card: r,
            treasure: r,
            relic: r,
            potion: r,
            monster_hp: r,
            ai: r,
            shuffle: r,
            card_random: r,
            misc: r,
            map: r,
            // AbstractDungeon.cardBlizzStartOffset (J:dungeons/AbstractDungeon.java:223)
            card_blizz_randomizer: 5,
            blizzard_potion_mod: 0,
            logic_unseeded: StsRandom::new(seed ^ 0x5EED_C0DE),
            neow: None,
        }
        .rng_fixed(seed)
    }

    /// Under the RNG Fix mod (`super::fix`): the twelve streams of `generateSeeds` each on a seed of its own.
    fn rng_fixed(mut self, seed: i64) -> Self {
        if super::fix::enabled() {
            let k = super::fix::stream_seeds(seed);
            self.monster = StsRandom::new(k[0]);
            self.event = StsRandom::new(k[1]);
            self.merchant = StsRandom::new(k[2]);
            self.card = StsRandom::new(k[3]);
            self.treasure = StsRandom::new(k[4]);
            self.relic = StsRandom::new(k[5]);
            self.potion = StsRandom::new(k[6]);
            self.monster_hp = StsRandom::new(k[7]);
            self.ai = StsRandom::new(k[8]);
            self.shuffle = StsRandom::new(k[9]);
            self.card_random = StsRandom::new(k[10]);
            self.misc = StsRandom::new(k[11]);
        }
        self
    }

    pub fn get(&self, s: Stream) -> &StsRandom {
        match s {
            Stream::MonsterRng => &self.monster,
            Stream::MapRng => &self.map,
            Stream::EventRng => &self.event,
            Stream::MerchantRng => &self.merchant,
            Stream::CardRng => &self.card,
            Stream::TreasureRng => &self.treasure,
            Stream::RelicRng => &self.relic,
            Stream::PotionRng => &self.potion,
            Stream::MonsterHpRng => &self.monster_hp,
            Stream::AiRng => &self.ai,
            Stream::ShuffleRng => &self.shuffle,
            Stream::CardRandomRng => &self.card_random,
            Stream::MiscRng => &self.misc,
            Stream::NeowRng => self
                .neow
                .as_ref()
                .expect("NeowEvent.rng is null (set by blessing())"),
        }
    }

    pub fn get_mut(&mut self, s: Stream) -> &mut StsRandom {
        match s {
            Stream::MonsterRng => &mut self.monster,
            Stream::MapRng => &mut self.map,
            Stream::EventRng => &mut self.event,
            Stream::MerchantRng => &mut self.merchant,
            Stream::CardRng => &mut self.card,
            Stream::TreasureRng => &mut self.treasure,
            Stream::RelicRng => &mut self.relic,
            Stream::PotionRng => &mut self.potion,
            Stream::MonsterHpRng => &mut self.monster_hp,
            Stream::AiRng => &mut self.ai,
            Stream::ShuffleRng => &mut self.shuffle,
            Stream::CardRandomRng => &mut self.card_random,
            Stream::MiscRng => &mut self.misc,
            Stream::NeowRng => self
                .neow
                .as_mut()
                .expect("NeowEvent.rng is null (set by blessing())"),
        }
    }

    /// The sum of the 13 streams' counters (the `rng` component of the dequeue record's light
    /// tuple, docs/contracts/traces.md §2.3).
    pub fn counter_sum(&self) -> i64 {
        Stream::ALL
            .iter()
            .map(|&s| self.get(s).counter as i64)
            .sum()
    }

    /// The per-floor reseed of `nextRoomTransition` (J:dungeons/AbstractDungeon.java:1864-1868),
    /// plus the R-COURIER stream.
    pub fn reseed_floor(&mut self, seed: i64, floor_num: i32) {
        let s = seed.wrapping_add(floor_num as i64);
        self.monster_hp = StsRandom::new(s);
        self.ai = StsRandom::new(s);
        self.shuffle = StsRandom::new(s);
        self.card_random = StsRandom::new(s);
        self.misc = StsRandom::new(s);
        self.logic_unseeded = StsRandom::new(s ^ 0x5EED_C0DE);
        if super::fix::enabled() {
            // The RNG Fix mod's insert, right after the game's own reseed: each on its own seed plus the floor.
            let k = super::fix::stream_seeds(seed);
            let f = floor_num as i64;
            self.monster_hp = StsRandom::new(k[7].wrapping_add(f));
            self.ai = StsRandom::new(k[8].wrapping_add(f));
            self.shuffle = StsRandom::new(k[9].wrapping_add(f));
            self.card_random = StsRandom::new(k[10].wrapping_add(f));
            self.misc = StsRandom::new(k[11].wrapping_add(f));
        }
    }
}
