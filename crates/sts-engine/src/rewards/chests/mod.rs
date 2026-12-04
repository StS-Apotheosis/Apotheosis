//! Java: com/megacrit/cardcrawl/rewards/chests/AbstractChest.java,
//! com/megacrit/cardcrawl/rewards/chests/SmallChest.java,
//! com/megacrit/cardcrawl/rewards/chests/MediumChest.java,
//! com/megacrit/cardcrawl/rewards/chests/LargeChest.java and
//! com/megacrit/cardcrawl/rewards/chests/BossChest.java — the treasure rooms' chests: the
//! treasureRng pre-roll of the reward (`randomizeReward`, in the constructor), the click that
//! opens it (`update`, consumed in the room stage), `open` (the relic hooks, the gold and relic
//! items, then the combat reward screen) and the boss chest's three relics and relic screen.
//! Images, hitboxes, sounds and the shine effects are display.

use crate::characters::abstract_player::get_relic;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::RelicTier;
use crate::generated::ids::RelicId;
use crate::num::java_math_round_f32;
use crate::relics::{self, Relic};
use crate::rng;
use crate::rooms::abstract_room;
use crate::screens::{boss_relic_select_screen, combat_reward_screen};
use crate::site;

/// The chest's class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestKind {
    /// `SmallChest` (J:rewards/chests/SmallChest.java:8-19).
    Small,
    /// `MediumChest` (J:rewards/chests/MediumChest.java:8-19).
    Medium,
    /// `LargeChest` (J:rewards/chests/LargeChest.java:8-19).
    Large,
    /// `BossChest` (J:rewards/chests/BossChest.java).
    Boss,
}

impl ChestKind {
    pub const fn java_class(self) -> &'static str {
        match self {
            ChestKind::Small => "rewards.chests.SmallChest",
            ChestKind::Medium => "rewards.chests.MediumChest",
            ChestKind::Large => "rewards.chests.LargeChest",
            ChestKind::Boss => "rewards.chests.BossChest",
        }
    }
}

/// `AbstractChest.RelicReward` (:218-222).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelicReward {
    CommonRelic,
    UncommonRelic,
    RareRelic,
}

impl RelicReward {
    /// The enum constant's name (the canonical dump's `relic_reward`).
    pub const fn java_name(self) -> &'static str {
        match self {
            RelicReward::CommonRelic => "COMMON_RELIC",
            RelicReward::UncommonRelic => "UNCOMMON_RELIC",
            RelicReward::RareRelic => "RARE_RELIC",
        }
    }
}

/// `AbstractChest`'s logic fields (:27-37) and `BossChest.relics` (J:rewards/chests/
/// BossChest.java:20).
#[derive(Clone, Debug, PartialEq)]
pub struct Chest {
    pub kind: ChestKind,
    /// `isOpen` (:29).
    pub is_open: bool,
    /// `COMMON_CHANCE`, `UNCOMMON_CHANCE`, `RARE_CHANCE`, `GOLD_CHANCE`, `GOLD_AMT` (:30-34):
    /// instance fields set by the subclass constructors.
    pub common_chance: i32,
    pub uncommon_chance: i32,
    pub rare_chance: i32,
    pub gold_chance: i32,
    pub gold_amt: i32,
    /// `relicReward` (:35): `null` on a boss chest (it never calls `randomizeReward`).
    pub relic_reward: Option<RelicReward>,
    /// `goldReward` (:36).
    pub gold_reward: bool,
    /// `cursed` (:37): nothing in scope sets it (no writer in the game's code).
    pub cursed: bool,
    /// `BossChest.relics`: the three boss relics, taken from the boss pool in the constructor.
    pub relics: Vec<Relic>,
    /// Not Java: the agent's click on the chest (the oracle's `opt 0`), consumed by [`update`]
    /// in the next pass's room stage.
    pub click: bool,
}

impl Chest {
    fn base(kind: ChestKind) -> Chest {
        Chest {
            kind,
            is_open: false,
            common_chance: 0,
            uncommon_chance: 0,
            rare_chance: 0,
            gold_chance: 0,
            gold_amt: 0,
            relic_reward: None,
            gold_reward: false,
            cursed: false,
            relics: Vec::new(),
            click: false,
        }
    }

    /// `new SmallChest()` (J:rewards/chests/SmallChest.java:8-19): 75/25/0, gold 50% of 25, then
    /// `randomizeReward()`.
    pub fn small(g: &mut Game) -> Chest {
        let mut c = Chest::base(ChestKind::Small);
        c.common_chance = 75;
        c.uncommon_chance = 25;
        c.rare_chance = 0;
        c.gold_chance = 50;
        c.gold_amt = 25;
        c.randomize_reward(g);
        c
    }

    /// `new MediumChest()` (J:rewards/chests/MediumChest.java:8-19): 35/50/15, gold 35% of 50.
    pub fn medium(g: &mut Game) -> Chest {
        let mut c = Chest::base(ChestKind::Medium);
        c.common_chance = 35;
        c.uncommon_chance = 50;
        c.rare_chance = 15;
        c.gold_chance = 35;
        c.gold_amt = 50;
        c.randomize_reward(g);
        c
    }

    /// `new LargeChest()` (J:rewards/chests/LargeChest.java:8-19): 0/75/25, gold 50% of 75.
    pub fn large(g: &mut Game) -> Chest {
        let mut c = Chest::base(ChestKind::Large);
        c.common_chance = 0;
        c.uncommon_chance = 75;
        c.rare_chance = 25;
        c.gold_chance = 50;
        c.gold_amt = 75;
        c.randomize_reward(g);
        c
    }

    /// `new BossChest()` (J:rewards/chests/BossChest.java:22-41): three
    /// `returnRandomRelic(BOSS)` (the boss pool's head, no RNG); the "Blight Chests" branch is an
    /// Act-4 custom mod. No `randomizeReward`.
    pub fn boss(g: &mut Game) -> Chest {
        let mut c = Chest::base(ChestKind::Boss);
        c.relics.clear();
        for _ in 0..3 {
            let r = abstract_dungeon::return_random_relic(g, RelicTier::Boss);
            c.relics.push(r);
        }
        c
    }

    /// `randomizeReward()` (:43-55): one `treasureRng.random(0, 99)`; gold below `GOLD_CHANCE`;
    /// the relic tier by the common and uncommon chances.
    fn randomize_reward(&mut self, g: &mut Game) {
        let roll = rng!(
            g,
            TreasureRng.random_range(0, 99),
            site!("AbstractChest#randomizeReward")
        );
        if roll < self.gold_chance {
            self.gold_reward = true;
        }
        self.relic_reward = Some(if roll < self.common_chance {
            RelicReward::CommonRelic
        } else if roll < self.uncommon_chance + self.common_chance {
            RelicReward::UncommonRelic
        } else {
            RelicReward::RareRelic
        });
    }
}

/// Not Java: the determinizer's re-roll of a closed chest's pre-roll (`crate::determinize`;
/// docs/research/2026-10-04-stage3-design.md §2.3 item 4): the subclass constructor run again
/// on the determinized `treasureRng` (its constants and one `randomizeReward` roll), the size
/// kept. An open chest has shown its reward, and a boss chest holds no pre-roll (its three relics
/// are public once its screen opened, and a skip reopens it on the same three): both are left.
pub fn redetermine(g: &mut Game) {
    let Some(c) = &g.room.chest else {
        return;
    };
    if c.is_open || c.kind == ChestKind::Boss {
        return;
    }
    let (kind, click) = (c.kind, c.click);
    let mut fresh = match kind {
        ChestKind::Small => Chest::small(g),
        ChestKind::Medium => Chest::medium(g),
        ChestKind::Large => Chest::large(g),
        ChestKind::Boss => unreachable!("a boss chest keeps its relics"),
    };
    fresh.click = click;
    *g.room.chest.as_mut().expect("a chest") = fresh;
}

/// `keyRequirement()` (:39-42): `isOpen = true`, then true (no chest overrides it).
fn key_requirement(g: &mut Game) -> bool {
    g.room.chest.as_mut().expect("a chest").is_open = true;
    true
}

/// `AbstractChest.update()` (:122-131): a click on the hitbox while no screen is up and the chest
/// is closed opens it (`open(false)`; `BossChest.open` ignores the argument).
pub fn update(g: &mut Game) {
    let Some(chest) = g.room.chest.as_mut() else {
        return;
    };
    let clicked = std::mem::take(&mut chest.click);
    if clicked && !g.ui.is_screen_up && !chest.is_open && key_requirement(g) {
        // InputHelper.justClickedLeft = false
        open(g, false);
    }
}

/// `open(bossChest)`: `AbstractChest.open` (:57-120) or `BossChest.open` (J:rewards/chests/
/// BossChest.java:44-57) by the chest's class.
pub fn open(g: &mut Game, boss_chest: bool) {
    let kind = g.room.chest.as_ref().expect("a chest").kind;
    if kind == ChestKind::Boss {
        open_boss(g);
    } else {
        open_base(g, boss_chest);
    }
}

/// `AbstractChest.open(bossChest)` (:57-120).
fn open_base(g: &mut Game, boss_chest: bool) {
    // proceedButton.setLabel(TEXT[0]): text
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::on_chest_open(g, i, boss_chest);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    // sound: display
    // Not Java: crate::world (the pre-roll, hidden while the chest was closed, is read here).
    crate::world::mark(g, crate::world::WorldRead::Chest);
    let chest = g.room.chest.as_ref().expect("a chest");
    let (gold_reward, gold_amt, cursed, relic_reward) = (
        chest.gold_reward,
        chest.gold_amt,
        chest.cursed,
        chest.relic_reward,
    );
    if gold_reward {
        // Settings.isDailyRun is false: `Math.round(treasureRng.random(GOLD_AMT * 0.9F,
        // GOLD_AMT * 1.1F))` (javap: i2f, fmul, i2f, fmul, random(FF)F, Math.round(F)I).
        let lo = gold_amt as f32 * 0.9;
        let hi = gold_amt as f32 * 1.1;
        let roll = rng!(
            g,
            TreasureRng.random_f_between(lo, hi),
            site!("AbstractChest#open")
        );
        let gold = java_math_round_f32(roll);
        abstract_room::add_gold_to_rewards(g, gold);
    }
    if cursed {
        // :85-87 `topLevelEffects.add(new ShowCardAndObtainEffect(returnRandomCurse(), …))`:
        // nothing in scope writes `cursed` (no caller in the game's code), so this branch is
        // unreachable; it would need the curse pool and the obtain effect (tracks C, D).
        crate::content_missing(
            g,
            "AbstractChest.open: a cursed chest (unreachable: no writer)",
        );
        return;
    }
    match relic_reward {
        Some(RelicReward::CommonRelic) => abstract_room::add_relic_to_rewards(g, RelicTier::Common),
        Some(RelicReward::UncommonRelic) => {
            abstract_room::add_relic_to_rewards(g, RelicTier::Uncommon)
        }
        Some(RelicReward::RareRelic) => abstract_room::add_relic_to_rewards(g, RelicTier::Rare),
        // :102-103 logger.info("ERROR: Unspecified reward"): a boss chest never comes here.
        None => {}
    }
    // :92-94 `Settings.isFinalActAvailable && !Settings.hasSapphireKey`: the sapphire key,
    // linked to the room's last reward (the relic just added; Matryoshka's comes before it).
    if g.final_act.available && !g.final_act.sapphire {
        let last = g.room.rewards.len() - 1;
        abstract_room::add_sapphire_key(g, last);
    }
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::on_chest_open_after(g, i, boss_chest);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    combat_reward_screen::open(g);
}

/// `BossChest.open(bossChest)` (J:rewards/chests/BossChest.java:44-57): every relic but
/// Matryoshka gets `onChestOpen(true)`; then the boss relic screen opens on the chest's relics.
/// The "Blight Chests" branch is an Act-4 custom mod.
fn open_boss(g: &mut Game) {
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        if g.player.relics[i].id != RelicId::Matryoshka {
            relics::on_chest_open(g, i, true);
        }
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    // proceedButton.setLabel(TEXT[0]): text; sound: display
    let relics = g.room.chest.as_ref().expect("a chest").relics.clone();
    boss_relic_select_screen::open(g, relics);
}

/// `BossChest.close()` (J:rewards/chests/BossChest.java:60-63): `isOpen = false` (the sound is
/// display). The base `close()` (:133-134) does nothing.
pub fn close(g: &mut Game) {
    if let Some(chest) = g.room.chest.as_mut()
        && chest.kind == ChestKind::Boss
    {
        chest.is_open = false;
    }
}

/// Whether the player holds the relic class `id` (for Matryoshka's exclusion and tests).
pub fn player_has(g: &Game, id: RelicId) -> bool {
    get_relic(g, id).is_some()
}
