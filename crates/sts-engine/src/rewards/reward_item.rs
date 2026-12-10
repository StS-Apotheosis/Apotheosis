//! Java: com/megacrit/cardcrawl/rewards/RewardItem.java — one item of a reward screen: its kind,
//! what it holds (gold with Golden Idol's bonus, a relic object, a potion, a card reward's cards),
//! the constructors' logic (`applyGoldBonus`, `getRewardCards`), `incrementGold` and
//! `claimReward`.
//!
//! **Objects.** Java's `CombatRewardScreen.rewards` is a shallow copy of `room.rewards`
//! (`new ArrayList<>(room.rewards)`, J:screens/CombatRewardScreen.java:69): the same `RewardItem`
//! objects in two lists. The engine holds values in both lists; nothing mutates an item through
//! `room.rewards` once the screen has copied them (`incrementGold` runs in combat, before the
//! screen opens; the screen's `claimReward`, `takeReward` and the Singing Bowl remove items from
//! the screen's list only), so the copies never disagree; the one write that reaches a shared
//! object from its partner, a key link's claim marking the other item done and ignored, marks
//! both copies (`mark_link_done`).
//!
//! **Cards.** A card reward's cards are new card objects no pile holds (`makeCopy()` of the pool's
//! instances, J:dungeons/AbstractDungeon.java:1582-1584); the engine keeps them in the combat's
//! card arena ([`crate::cards::CardArena`], cleared at the next `preBattlePrep`) so that the card
//! reward screen's `rewardGroup` and the obtain effects address them as in combat. The obtain
//! copies the value into the master deck (`soul_group::obtain`).
//!
//! **The keys** (behind the final act): a SAPPHIRE_KEY item and the chest's RELIC item name each
//! other (`relicLink`, [`RewardItem::relic_link`]: whichever is claimed marks the other done and
//! ignored), an EMERALD_KEY item names nothing; claiming a key queues its `ObtainKeyEffect`.
//!
//! **Not ported:** `isBoss` (the icon), `text`, the hitbox, the glow effects, `flashTimer`,
//! `redText`, the reticle, the tips and `recordCardSkipMetrics` (metrics).

use crate::cards::CardRef;
use crate::characters::abstract_player;
use crate::cov;
use crate::coverage::Cov;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CurrentScreen;
use crate::generated::ids::RelicId;
use crate::num::jround;
use crate::potions::Potion;
use crate::relics::{self, Relic};
use crate::rooms::RoomClass;
use crate::screens::card_reward_screen;
use crate::vfx::{self, obtain_key_effect, obtain_key_effect::KeyColor};

/// Not Java: how a reward item's hidden part was drawn, while no reward screen has shown it (the
/// determinizer's conditioning, `crate::determinize`; never dumped, cleared when the reward screen
/// copies the room's items). A combat event adds its rewards to `room.rewards` before its fight
/// (Dead Adventurer, Mushrooms, Colosseum, Mind Bloom, Mysterious Sphere, Masked Bandits): the
/// relic's identity, its tier when rolled and the gold's rolled part are hidden until the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenDraw {
    /// A RELIC item drawn from the pool of `tier` (`returnRandomRelic`, or the screenless or
    /// non-campfire redraw), the tier itself drawn by `returnRandomRelicTier()` when
    /// `tier_rolled`.
    Relic {
        tier: crate::generated::enums::RelicTier,
        tier_rolled: bool,
        kind: RelicDraw,
    },
    /// A GOLD item whose `rolled` part was `miscRng.random(lo, hi)` (the rest is fixed, public).
    Gold { rolled: i32, lo: i32, hi: i32 },
}

/// Which `returnRandom*Relic` drew a hidden reward relic ([`HiddenDraw::Relic`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelicDraw {
    /// `returnRandomRelic(tier)` (`addRelicToRewards(tier)`).
    Plain,
    /// `returnRandomScreenlessRelic(tier)` (Mysterious Sphere's rare).
    Screenless,
    /// `returnRandomNonCampfireRelic(tier)` (Black Star's second elite relic).
    NonCampfire,
}

/// `RewardItem.RewardType` (:673-681).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewardType {
    Card,
    Gold,
    Relic,
    Potion,
    StolenGold,
    EmeraldKey,
    SapphireKey,
}

impl RewardType {
    pub const fn java_name(self) -> &'static str {
        match self {
            RewardType::Card => "CARD",
            RewardType::Gold => "GOLD",
            RewardType::Relic => "RELIC",
            RewardType::Potion => "POTION",
            RewardType::StolenGold => "STOLEN_GOLD",
            RewardType::EmeraldKey => "EMERALD_KEY",
            RewardType::SapphireKey => "SAPPHIRE_KEY",
        }
    }
}

/// One `RewardItem` object: the logic fields (:45-62).
#[derive(Clone, Debug, PartialEq)]
pub struct RewardItem {
    /// `type` (:46).
    pub ty: RewardType,
    /// `goldAmt` (:49).
    pub gold_amt: i32,
    /// `bonusGold` (:50): Golden Idol's share, paid with the gold on claim.
    pub bonus_gold: i32,
    /// `relic` (:53): the constructed relic a RELIC item gives (`instantObtain` on claim).
    pub relic: Option<Relic>,
    /// `potion` (:54).
    pub potion: Option<Potion>,
    /// `cards` (:55): a CARD item's choices, in the arena.
    pub cards: Vec<CardRef>,
    /// `isDone` (:60): set by a click on the item (`update()`), consumed by the screen's
    /// `rewardViewUpdate`, reset when the claim fails.
    pub is_done: bool,
    /// `ignoreReward` (:61): set on the other item of a key link when one is claimed: a RELIC
    /// item then gives no relic, a SAPPHIRE_KEY item no key.
    pub ignore_reward: bool,
    /// `relicLink` (:51): the item a SAPPHIRE_KEY item and its chest's RELIC item name in each
    /// other (`new RewardItem(item, SAPPHIRE_KEY)`, :70-77), as the linked object's index in
    /// `room.rewards`, where both live from `addSapphireKey` on (Java shares the objects between
    /// the room's list and the screen's; an item of the screen's list finds its partner there
    /// by [`RewardItem::room_slot`]). `None` for every other item. Dumped as `relic_link`, the
    /// partner's index in the same list or null (canonical_state.md §6).
    pub relic_link: Option<u32>,
    /// Not Java: on the reward screen's list, the index in `room.rewards` of the object this
    /// item copies (`setupItemReward`'s `new ArrayList<>(room.rewards)` shares the objects;
    /// the engine copies values), so a successful claim also marks the room's object
    /// (`isDone` stays true on it, J:screens/CombatRewardScreen.java:128-133). `None` for an
    /// item the screen alone holds (the card rewards `setupItemReward` adds) and in
    /// `room.rewards` itself. Never dumped.
    pub room_slot: Option<u32>,
    /// Not Java: the item's hidden draw while no reward screen has shown it ([`HiddenDraw`]).
    /// Never dumped.
    pub hidden: Option<HiddenDraw>,
    /// Not Java: public rarity history, recorded once when this item is available for inspection.
    pub rarity_observed: bool,
    /// Not Java: whether this card reward was generated by `get_colorless_reward_cards`.
    pub rarity_colorless: bool,
}

impl RewardItem {
    fn base(ty: RewardType) -> RewardItem {
        RewardItem {
            ty,
            gold_amt: 0,
            bonus_gold: 0,
            relic: None,
            potion: None,
            cards: Vec::new(),
            is_done: false,
            ignore_reward: false,
            relic_link: None,
            room_slot: None,
            hidden: None,
            rarity_observed: false,
            rarity_colorless: false,
        }
    }

    /// `new RewardItem(int gold)` (:85-89): a GOLD item.
    pub fn gold(g: &Game, gold: i32) -> RewardItem {
        let mut it = RewardItem::base(RewardType::Gold);
        it.gold_amt = gold;
        it.apply_gold_bonus(gold_bonus_applies(g), false);
        it
    }

    /// `new RewardItem(int gold, boolean theft)` (:91-95): a STOLEN_GOLD item.
    pub fn stolen_gold(g: &Game, gold: i32) -> RewardItem {
        let mut it = RewardItem::base(RewardType::StolenGold);
        it.gold_amt = gold;
        it.apply_gold_bonus(gold_bonus_applies(g), true);
        it
    }

    /// `new RewardItem(AbstractRelic relic)` (:125-131): a RELIC item (the hitbox and text are
    /// display).
    pub fn relic(relic: Relic) -> RewardItem {
        let mut it = RewardItem::base(RewardType::Relic);
        it.relic = Some(relic);
        it
    }

    /// `new RewardItem(setRelicLink, EMERALD_KEY)` (:70-71, 78-82): an EMERALD_KEY item; its
    /// constructor does not keep the item it is given (the text and images are display).
    pub fn emerald_key() -> RewardItem {
        RewardItem::base(RewardType::EmeraldKey)
    }

    /// `new RewardItem(setRelicLink, SAPPHIRE_KEY)` (:70-77): a SAPPHIRE_KEY item linked to the
    /// item at `room.rewards[link]` (`relicLink = setRelicLink`; the caller links that item back,
    /// `setRelicLink.relicLink = this`).
    pub fn sapphire_key(link: u32) -> RewardItem {
        let mut it = RewardItem::base(RewardType::SapphireKey);
        it.relic_link = Some(link);
        it
    }

    /// `new RewardItem(AbstractPotion potion)` (:133-137): a POTION item.
    pub fn potion(potion: Potion) -> RewardItem {
        let mut it = RewardItem::base(RewardType::Potion);
        it.potion = Some(potion);
        it
    }

    /// `new RewardItem()` (:139-144): a CARD item whose cards are `getRewardCards()` (`isBoss` is
    /// the icon). `None` when the draw stops the episode (`abstract_dungeon::get_reward_cards`).
    pub fn card(g: &mut Game) -> Option<RewardItem> {
        let mut it = RewardItem::base(RewardType::Card);
        it.cards = abstract_dungeon::get_reward_cards(g)?;
        Some(it)
    }

    /// `new RewardItem(CardColor.COLORLESS)` (:146-162; Sensory Stone's): a CARD item whose cards
    /// are `getColorlessRewardCards()`, then every card through every relic's
    /// `onPreviewObtainCard` (the eggs), card by card (`isBoss` is the icon, the text display).
    /// `None` when the draw stops the episode (`abstract_dungeon::get_colorless_reward_cards`).
    pub fn colorless(g: &mut Game) -> Option<RewardItem> {
        let mut it = RewardItem::base(RewardType::Card);
        it.cards = abstract_dungeon::get_colorless_reward_cards(g)?;
        it.rarity_colorless = true;
        for &c in &it.cards {
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_preview_obtain_card(g, i, c);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
        }
        Some(it)
    }

    /// `applyGoldBonus(theft)` (:97-123): `bonusGold = 0`; for GOLD outside a TreasureRoom, Golden
    /// Idol adds `MathUtils.round(tmp * 0.25F)` (javap: `i2f`, `fmul 0.25f`, `round(F)`); the
    /// Midas and MonsterHunter daily mods are off. The text is display. `idol` is
    /// [`gold_bonus_applies`] of the game (read before the item is borrowed: the callers run
    /// inside combat, where the decision path may not allocate or clone).
    fn apply_gold_bonus(&mut self, idol: bool, theft: bool) {
        let tmp = self.gold_amt;
        self.bonus_gold = 0;
        if !theft && idol {
            self.bonus_gold = self.bonus_gold.wrapping_add(jround(tmp as f32 * 0.25));
        }
    }

    /// `incrementGold(gold)` (:164-174): `goldAmt += gold`, then `applyGoldBonus` again (GOLD and
    /// STOLEN_GOLD items only; other kinds log an error).
    pub fn increment_gold(&mut self, idol: bool, gold: i32) {
        match self.ty {
            RewardType::Gold => {
                self.gold_amt = self.gold_amt.wrapping_add(gold);
                self.apply_gold_bonus(idol, false);
            }
            RewardType::StolenGold => {
                self.gold_amt = self.gold_amt.wrapping_add(gold);
                self.apply_gold_bonus(idol, true);
            }
            _ => {
                // logger.info("ERROR: Using increment() wrong for RewardItem")
            }
        }
    }
}

/// `applyGoldBonus`'s two game reads (:106-108): `!(getCurrRoom() instanceof TreasureRoom)` (the
/// class itself, not `TreasureRoomBoss`) and `player.hasRelic("Golden Idol")`.
pub fn gold_bonus_applies(g: &Game) -> bool {
    g.room.class != RoomClass::TreasureRoom && abstract_player::has_relic(g, RelicId::GoldenIdol)
}

/// `claimReward()` (:263-350) on item `idx` of the combat reward screen's list; `true` when the
/// screen removes the item. POTION: Sozu takes it for nothing (`flash`, display), else
/// `player.obtainPotion` (false with no free slot; the POTION_TIP is pinned seen, the metrics
/// are not modelled). GOLD and STOLEN_GOLD: `gainGold(goldAmt [+ bonusGold])`. RELIC: not while a
/// GRID is up; `instantObtain()` unless `ignoreReward`; then its key link done and ignored. CARD:
/// the Question Card and Busted Crown flashes are display; under COMBAT_REWARD it opens the card
/// reward screen on the item's cards with `previousScreen = COMBAT_REWARD`, and the item stays.
/// SAPPHIRE_KEY: unless `ignoreReward`, `topLevelEffects.add(new ObtainKeyEffect(BLUE))`; then
/// its relic link done and ignored (the images' `dispose` is display). EMERALD_KEY:
/// `topLevelEffects.add(new ObtainKeyEffect(GREEN))`.
pub fn claim_reward(g: &mut Game, idx: usize) -> bool {
    match g.ui.combat_reward.rewards[idx].ty {
        RewardType::Potion => {
            if abstract_player::has_relic(g, RelicId::Sozu) {
                // getRelic("Sozu").flash(): display
                true
            } else {
                let p = g.ui.combat_reward.rewards[idx]
                    .potion
                    .clone()
                    .expect("a POTION item holds its potion");
                if abstract_player::obtain_potion(g, p) {
                    // POTION_TIP: pinned seen (O7); metricData.addPotionObtainData: metrics
                    true
                } else {
                    false
                }
            }
        }
        RewardType::Gold | RewardType::StolenGold => {
            // sound GOLD_GAIN: display
            let it = &g.ui.combat_reward.rewards[idx];
            let amount = if it.bonus_gold == 0 {
                it.gold_amt
            } else {
                it.gold_amt.wrapping_add(it.bonus_gold)
            };
            abstract_player::gain_gold(g, amount);
            true
        }
        RewardType::Relic => {
            if g.ui.screen == CurrentScreen::Grid {
                return false;
            }
            // `this.ignoreReward` and `this.relicLink` are the item's own fields: read here, before
            // `instantObtain`, whose `onEquip` may reopen the reward screen on another list
            // (Orrery, Cauldron), so `idx` names this item only until then.
            let (ignore, link) = {
                let it = &g.ui.combat_reward.rewards[idx];
                (it.ignore_reward, it.relic_link)
            };
            if !ignore {
                let r = g.ui.combat_reward.rewards[idx]
                    .relic
                    .clone()
                    .expect("a RELIC item holds its relic");
                relics::instant_obtain(g, r);
                // metricData.addRelicObtainData: metrics
            }
            // :310-313 `if (relicLink != null) { relicLink.isDone = true; relicLink.ignoreReward
            // = true; }`: the chest's sapphire key is given up.
            if let Some(link) = link {
                if !ignore {
                    cov!(g, Cov::SapphireKeyForgone);
                }
                mark_link_done(g, link);
            }
            true
        }
        RewardType::Card => {
            // hasRelic("Question Card") / hasRelic("Busted Crown"): flash(), display
            if g.ui.screen == CurrentScreen::CombatReward {
                let cards = g.ui.combat_reward.rewards[idx].cards.clone();
                card_reward_screen::open(g, &cards, Some(idx));
                g.ui.previous_screen = Some(CurrentScreen::CombatReward);
            }
            false
        }
        RewardType::SapphireKey => {
            if !g.ui.combat_reward.rewards[idx].ignore_reward {
                vfx::add_to_top_level(g, obtain_key_effect::new(KeyColor::Blue));
            }
            let link = g.ui.combat_reward.rewards[idx]
                .relic_link
                .expect("a SAPPHIRE_KEY item names its relic");
            mark_link_done(g, link);
            // img.dispose(), outlineImg.dispose(): display
            true
        }
        RewardType::EmeraldKey => {
            vfx::add_to_top_level(g, obtain_key_effect::new(KeyColor::Green));
            // img.dispose(), outlineImg.dispose(): display
            true
        }
    }
}

/// `relicLink.isDone = true; relicLink.ignoreReward = true;` (:311-312, :336-337) on the linked
/// object at `room.rewards[link]`: Java's one object is the room's item and, while the reward
/// screen lists it, the screen's copy too (the screen's item whose `room_slot` is `link`; the
/// screen's update claims it, with nothing given, when its turn in the list comes).
fn mark_link_done(g: &mut Game, link: u32) {
    if let Some(it) = g.room.rewards.get_mut(link as usize) {
        it.is_done = true;
        it.ignore_reward = true;
    }
    for it in &mut g.ui.combat_reward.rewards {
        if it.room_slot == Some(link) {
            it.is_done = true;
            it.ignore_reward = true;
        }
    }
}
