//! Java: com/megacrit/cardcrawl/neow/NeowReward.java — one of Neow's offers: its roll
//! (`NeowReward(int category)`, :52-62, on `NeowEvent.rng`), `activate()` (:199-309) and the
//! `update()` poll (:122-197) that consumes a deck grid's selection and creates the curse of
//! the CURSE drawback (DESIGN §4.8, §4.10). Not a class of `canonical_fields.json`: the objects
//! live in `NeowEvent.rewards`, a list with no canonical type (declared `[undeclared]` there;
//! what they decide shows in the legal list, the deck, the relics, gold and HP).

use crate::cards::damage_info::DamageInfo;
use crate::cards::{CardRef, abstract_card, card_group};
use crate::characters::abstract_player;
use crate::creature::{self, Creature};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::{
    CardRarity, DamageType, NeowRewardDrawback, NeowRewardType, RelicTier,
};
use crate::generated::ids::RelicId;
use crate::helpers::potion_helper;
use crate::relics::Relic;
use crate::rewards::reward_item::RewardType;
use crate::rng::Stream;
use crate::rooms::abstract_room;
use crate::screens::{card_reward_screen, combat_reward_screen, grid_select_screen};
use crate::vfx::card_manip::show_card_and_obtain_effect;
use crate::{rng, site};

/// `NeowReward`'s fields (:29-37): `optionLabel` is text (its numbers are [`NeowReward::params`]
/// for the RL env), `type`, `drawback` (NONE), `activated`, `hp_bonus`, `cursed`,
/// `drawbackDef` (the drawback's type again; its text is display). `GOLD_BONUS` 100 and
/// `LARGE_GOLD_BONUS` 250 are the literals the code uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeowReward {
    pub ty: NeowRewardType,
    pub drawback: NeowRewardDrawback,
    pub activated: bool,
    pub hp_bonus: i32,
    pub cursed: bool,
    /// `drawbackDef != null`: set with `drawback` in category 2.
    pub drawback_def: bool,
    /// Not Java (the label's numbers, public in the real text): the drawback's number, then the
    /// reward's (`hp_bonus`, 100, 250, `hp_bonus * 2`, the PERCENT_DAMAGE loss).
    pub params: [i32; 2],
}

/// `ArrayList<NeowReward>` as a declared field (`NeowEvent.rewards`, the `neow_rewards` type of
/// canonical_state.md §13): per reward `{activated, cursed, drawback, drawback_def (non-null),
/// hp_bonus, type}` (`optionLabel` is text derived from them; the oracle's `Canon.neowRewards`).
impl crate::canonical::fields::CanonField for Vec<NeowReward> {
    const TY: crate::canonical::fields::FieldType =
        crate::canonical::fields::FieldType::NeowRewards;
    fn canon(&self, _cx: &crate::canonical::dump::DumpCx<'_>) -> crate::canonical::json::Value {
        use crate::canonical::json::Value;
        Value::Arr(
            self.iter()
                .map(|r| {
                    Value::obj([
                        ("activated", Value::Bool(r.activated)),
                        ("cursed", Value::Bool(r.cursed)),
                        ("drawback", Value::str(r.drawback.java_name())),
                        ("drawback_def", Value::Bool(r.drawback_def)),
                        ("hp_bonus", Value::Int(r.hp_bonus as i64)),
                        ("type", Value::str(r.ty.java_name())),
                    ])
                })
                .collect(),
        )
    }
    fn perturb(&mut self) {
        self.clear();
    }
    /// The label's numbers (`params`, not Java) are not in the record: they start at 0.
    fn load(
        v: &crate::canonical::json::Value,
        _cx: &crate::canonical::load::LoadCx<'_>,
    ) -> Result<Self, crate::canonical::load::LoadError> {
        use crate::canonical::load::{self, LoadError};
        if v.is_null() {
            return Ok(Vec::new());
        }
        load::as_arr(v)?
            .iter()
            .map(|r| {
                let ty = load::as_str(load::key(r, "type")?)?;
                let drawback = load::as_str(load::key(r, "drawback")?)?;
                Ok(NeowReward {
                    ty: NeowRewardType::from_java_name(ty)
                        .ok_or_else(|| LoadError::bad(format!("no NeowRewardType {ty:?}")))?,
                    drawback: NeowRewardDrawback::from_java_name(drawback).ok_or_else(|| {
                        LoadError::bad(format!("no NeowRewardDrawback {drawback:?}"))
                    })?,
                    activated: load::as_bool(load::key(r, "activated")?)?,
                    hp_bonus: load::as_i32(load::key(r, "hp_bonus")?)?,
                    cursed: load::as_bool(load::key(r, "cursed")?)?,
                    drawback_def: load::as_bool(load::key(r, "drawback_def")?)?,
                    params: [0; 2],
                })
            })
            .collect()
    }
}

impl NeowReward {
    /// `NeowReward(boolean firstMini)` (:39-50): the mini blessing's two offers (`bossCount == 0`:
    /// unreachable under the typed seed, where `bossCount` is 1).
    pub fn new_mini(g: &Game, first_mini: bool) -> NeowReward {
        let hp_bonus = hp_bonus(g);
        let ty = if first_mini {
            NeowRewardType::ThreeEnemyKill
        } else {
            NeowRewardType::TenPercentHpBonus
        };
        NeowReward {
            ty,
            drawback: NeowRewardDrawback::None,
            activated: false,
            hp_bonus,
            cursed: false,
            drawback_def: false,
            params: [0, reward_param(ty, hp_bonus)],
        }
    }

    /// `NeowReward(int category)` (:52-62): `hp_bonus = (int)(maxHealth * 0.1F)` (javap: i2f,
    /// fmul 0.1f, f2i), the category's options ([`reward_options`]: category 2 rolls the drawback
    /// first), one picked on `NeowEvent.rng.random(0, size - 1)`.
    pub fn new(g: &mut Game, category: i32) -> NeowReward {
        let hp_bonus = hp_bonus(g);
        let mut r = NeowReward {
            ty: NeowRewardType::ThreeCards,
            drawback: NeowRewardDrawback::None,
            activated: false,
            hp_bonus,
            cursed: false,
            drawback_def: false,
            params: [0, 0],
        };
        let options = reward_options(g, &mut r, category);
        let k = rng!(
            g,
            NeowRng.random_range(0, options.len() as i32 - 1),
            site!("NeowReward#<init>")
        );
        let (ty, param) = options[k as usize];
        // `if (drawback != NONE && drawbackDef != null) optionLabel += drawbackDef.desc`
        r.ty = ty;
        r.params[1] = param;
        r
    }

    /// The reward's option row for the RL env: `label` the reward type, `p[0]` the drawback,
    /// `p[1]` the button slot, `p[2]` and `p[3]` the label's numbers ([`Self::params`]: the
    /// drawback's, the reward's; DESIGN §7.4 NEOW).
    pub fn option_row(&self, slot: usize) -> crate::events::OptionRow {
        crate::events::OptionRow {
            label: self.ty.index() as i32,
            p: [
                self.drawback.index() as i32,
                slot as i32,
                self.params[0],
                self.params[1],
            ],
            names: None,
            enabled: true,
        }
    }
}

/// `(int)(AbstractDungeon.player.maxHealth * 0.1F)` (:40, :53).
fn hp_bonus(g: &Game) -> i32 {
    (g.player.c.max_hp as f32 * 0.1) as i32
}

/// The number a drawback's label carries (`getRewardDrawbackOptions`, :64-75): `hp_bonus` for
/// TEN_PERCENT_HP_LOSS, `currentHealth / 10 * 3` (Java int division; `hp` the HP at the roll)
/// for PERCENT_DAMAGE, none (0) for the others.
fn drawback_param(d: NeowRewardDrawback, hp_bonus: i32, hp: i32) -> i32 {
    match d {
        NeowRewardDrawback::TenPercentHpLoss => hp_bonus,
        NeowRewardDrawback::PercentDamage => hp.wrapping_div(10).wrapping_mul(3),
        NeowRewardDrawback::NoGold | NeowRewardDrawback::Curse | NeowRewardDrawback::None => 0,
    }
}

/// The number a reward's label carries (`getRewardOptions`, :77-120; the mini blessing's
/// TEN_PERCENT_HP_BONUS, :39-50): `hp_bonus`, 100, 250, `hp_bonus * 2`, none (0) for the others.
fn reward_param(ty: NeowRewardType, hp_bonus: i32) -> i32 {
    match ty {
        NeowRewardType::TenPercentHpBonus => hp_bonus,
        NeowRewardType::HundredGold => 100,
        NeowRewardType::TwoFiftyGold => 250,
        NeowRewardType::TwentyPercentHpBonus => hp_bonus.wrapping_mul(2),
        _ => 0,
    }
}

/// Not Java (the state reader, `NeowEvent`'s `relabel`): a rolled reward's label numbers
/// ([`NeowReward::params`]) from its record and `hp`, the HP at its roll: the numbers the roll
/// wrote ([`NeowReward::new`], [`NeowReward::new_mini`]).
pub fn label_params(r: &NeowReward, hp: i32) -> [i32; 2] {
    [
        drawback_param(r.drawback, r.hp_bonus, hp),
        reward_param(r.ty, r.hp_bonus),
    ]
}

/// `getRewardDrawbackOptions()` (:64-75): the four drawbacks in order, with their label numbers
/// ([`drawback_param`]).
fn drawback_options(g: &Game, hp_bonus: i32) -> [(NeowRewardDrawback, i32); 4] {
    [
        NeowRewardDrawback::TenPercentHpLoss,
        NeowRewardDrawback::NoGold,
        NeowRewardDrawback::Curse,
        NeowRewardDrawback::PercentDamage,
    ]
    .map(|d| (d, drawback_param(d, hp_bonus, g.player.c.hp)))
}

/// `getRewardOptions(category)` (:77-120): the category's `(type, label number)` list. Category
/// 2 rolls `drawbackDef` on `NeowEvent.rng.random(0, 3)` first and leaves out the reward its
/// drawback contradicts. `RANDOM_COLORLESS` and `RANDOM_COLORLESS_2` are offered under every
/// content mask, as the jar offers them (since M3 track X; notes/archive/m3.review.md item 8 left them out
/// under Masked content while the colorless cards were unported).
fn reward_options(g: &mut Game, r: &mut NeowReward, category: i32) -> Vec<(NeowRewardType, i32)> {
    let mut v = Vec::with_capacity(7);
    let hp_bonus = r.hp_bonus;
    let mut push = |ty| v.push((ty, reward_param(ty, hp_bonus)));
    match category {
        0 => {
            push(NeowRewardType::ThreeCards);
            push(NeowRewardType::OneRandomRareCard);
            push(NeowRewardType::RemoveCard);
            push(NeowRewardType::UpgradeCard);
            push(NeowRewardType::TransformCard);
            push(NeowRewardType::RandomColorless);
        }
        1 => {
            push(NeowRewardType::ThreeSmallPotions);
            push(NeowRewardType::RandomCommonRelic);
            push(NeowRewardType::TenPercentHpBonus);
            push(NeowRewardType::ThreeEnemyKill);
            push(NeowRewardType::HundredGold);
        }
        2 => {
            let drawbacks = drawback_options(g, r.hp_bonus);
            let k = rng!(
                g,
                NeowRng.random_range(0, drawbacks.len() as i32 - 1),
                site!("NeowReward#getRewardOptions")
            );
            let (d, dp) = drawbacks[k as usize];
            r.drawback = d;
            r.drawback_def = true;
            r.params[0] = dp;
            push(NeowRewardType::RandomColorless2);
            if r.drawback != NeowRewardDrawback::Curse {
                push(NeowRewardType::RemoveTwo);
            }
            push(NeowRewardType::OneRareRelic);
            push(NeowRewardType::ThreeRareCards);
            if r.drawback != NeowRewardDrawback::NoGold {
                push(NeowRewardType::TwoFiftyGold);
            }
            push(NeowRewardType::TransformTwoCards);
            if r.drawback != NeowRewardDrawback::TenPercentHpLoss {
                push(NeowRewardType::TwentyPercentHpBonus);
            }
        }
        3 => push(NeowRewardType::BossRelic),
        _ => {}
    }
    v
}

/// `NeowEvent.rewards` of the current room's event (its `EventData::Neow` fields).
fn rewards(g: &Game) -> &Vec<NeowReward> {
    match &crate::events::ev(g).data {
        crate::events::EventData::Neow(f) => &f.rewards,
        other => unreachable!("Neow reward poll without the Neow event: {other:?}"),
    }
}

/// [`rewards`], to write.
fn rewards_mut(g: &mut Game) -> &mut Vec<NeowReward> {
    match &mut crate::events::ev_mut(g).data {
        crate::events::EventData::Neow(f) => &mut f.rewards,
        other => unreachable!("Neow reward poll without the Neow event: {other:?}"),
    }
}

/// `update()` (:122-197) of the reward at `rewards[k]`: while `activated`, a non-empty grid
/// selection is consumed by the type (UPGRADE_CARD upgrades the card; REMOVE_CARD/REMOVE_TWO
/// remove them; TRANSFORM_CARD/TRANSFORM_TWO_CARDS transform on `NeowEvent.rng` and obtain the
/// results through `ShowCardAndObtainEffect`s on `topLevelEffects`), then `selectedCards.clear()`,
/// `cancelButton.hide()`, the POST_NEOW save (O7 stubs it), `activated = false`; then the CURSE
/// drawback's curse (`getCardWithoutRng(CURSE)` on `cardRng`) is created once (R-GATE: the pass
/// after `activate`, DESIGN §4.8). The purge, shine and sound effects are cosmetic.
pub fn update(g: &mut Game, k: usize) {
    let r = &rewards(g)[k];
    if !r.activated {
        return;
    }
    let ty = r.ty;
    if !g.ui.grid.deck_selected.is_empty() {
        let sel = crate::events::deck_selected_uids(g);
        match ty {
            NeowRewardType::UpgradeCard => {
                // Through the held card's content gate (`abstract_card::upgrade_in`): a run of
                // another character picks a starter card whose class is not ported yet.
                if let Some(i) = card_group::master_card_index(g, sel[0]) {
                    abstract_card::upgrade_in(g, abstract_card::CardAt::Master(i));
                }
                // ShowCardBrieflyEffect(makeStatEquivalentCopy), UpgradeShineEffect: cosmetic
            }
            NeowRewardType::RemoveCard => {
                // CARD_EXHAUST sound, PurgeCardEffect: cosmetic
                card_group::master_deck_remove_card(g, sel[0]);
            }
            NeowRewardType::RemoveTwo => {
                card_group::master_deck_remove_card(g, sel[0]);
                card_group::master_deck_remove_card(g, sel[1]);
            }
            NeowRewardType::TransformCard => {
                if let Some(c) = card_group::master_card(g, sel[0]).cloned() {
                    let t = abstract_dungeon::transform_card(g, &c, false, Stream::NeowRng);
                    card_group::master_deck_remove_card(g, sel[0]);
                    if let Some(t) = t {
                        obtain_top_level(g, t);
                    }
                }
            }
            NeowRewardType::TransformTwoCards => {
                let t1 = card_group::master_card(g, sel[0]).cloned();
                let t2 = card_group::master_card(g, sel[1]).cloned();
                card_group::master_deck_remove_card(g, sel[0]);
                card_group::master_deck_remove_card(g, sel[1]);
                if let Some(t1) = t1 {
                    let t = abstract_dungeon::transform_card(g, &t1, false, Stream::NeowRng);
                    if let Some(t) = t {
                        obtain_top_level(g, t);
                    }
                }
                if let Some(t2) = t2 {
                    let t = abstract_dungeon::transform_card(g, &t2, false, Stream::NeowRng);
                    if let Some(t) = t {
                        obtain_top_level(g, t);
                    }
                }
            }
            // logger.info("[ERROR] Missing Neow Reward Type")
            _ => {}
        }
        g.ui.grid.deck_selected.clear();
        crate::ui::cancel_button::hide(g); // overlayMenu.cancelButton.hide()
        // SaveHelper.saveIfAppropriate(POST_NEOW): stubbed (O7)
        rewards_mut(g)[k].activated = false;
    }
    let cursed = rewards(g)[k].cursed;
    if cursed {
        rewards_mut(g)[k].cursed = false;
        let c = abstract_dungeon::get_card_without_rng_curse(g);
        obtain_top_level(g, c);
    }
}

/// `topLevelEffects.add(new ShowCardAndObtainEffect(card, …))`.
fn obtain_top_level(g: &mut Game, card: CardRef) {
    let e = show_card_and_obtain_effect::new(g, card);
    g.fx.top_level.push(e);
}

/// `activate()` (:199-309) of the reward at `rewards[k]`: `activated = true`, the drawback
/// (CURSE: `cursed` for the next poll; NO_GOLD: `loseGold(gold)`; TEN_PERCENT_HP_LOSS:
/// `decreaseMaxHealth(hp_bonus)`; PERCENT_DAMAGE: `damage(new DamageInfo(null,
/// currentHealth / 10 * 3, HP_LOSS))`), then the reward. `addNeowData` is metrics.
pub fn activate(g: &mut Game, k: usize) {
    let (ty, drawback, hp_bonus) = {
        let r = &mut rewards_mut(g)[k];
        r.activated = true;
        (r.ty, r.drawback, r.hp_bonus)
    };
    match drawback {
        NeowRewardDrawback::Curse => {
            rewards_mut(g)[k].cursed = true;
        }
        NeowRewardDrawback::NoGold => {
            let gold = g.player.c.gold;
            abstract_player::lose_gold(g, gold);
        }
        NeowRewardDrawback::TenPercentHpLoss => {
            creature::decrease_max_health(g, Creature::Player, hp_bonus);
        }
        NeowRewardDrawback::PercentDamage => {
            let amt = g.player.c.hp.wrapping_div(10).wrapping_mul(3);
            let mut info = DamageInfo::new(None, amt, DamageType::HpLoss);
            abstract_player::damage(g, &mut info);
        }
        // logger.info("[ERROR] Missing Neow Reward Drawback: NONE")
        NeowRewardDrawback::None => {}
    }
    match ty {
        NeowRewardType::UpgradeCard => {
            let cards = card_group::master_deck_upgradable(g);
            grid_select_screen::open_master_deck(g, cards, 1, true, false, false, false);
        }
        NeowRewardType::RemoveCard => {
            let cards = card_group::master_deck_purgeable(g);
            grid_select_screen::open_master_deck(g, cards, 1, false, false, false, true);
        }
        NeowRewardType::RemoveTwo => {
            let cards = card_group::master_deck_purgeable(g);
            grid_select_screen::open_master_deck(g, cards, 2, false, false, false, false);
        }
        NeowRewardType::TransformCard => {
            let cards = card_group::master_deck_purgeable(g);
            grid_select_screen::open_master_deck(g, cards, 1, false, true, false, false);
        }
        NeowRewardType::TransformTwoCards => {
            let cards = card_group::master_deck_purgeable(g);
            grid_select_screen::open_master_deck(g, cards, 2, false, false, false, false);
        }
        NeowRewardType::RandomColorless2 | NeowRewardType::RandomColorless => {
            let rare_only = ty == NeowRewardType::RandomColorless2;
            let Some(cards) = colorless_reward_cards(g, rare_only) else {
                return;
            };
            card_reward_screen::open(g, &cards, None);
        }
        NeowRewardType::ThreeRareCards => {
            let cards = reward_cards(g, true);
            card_reward_screen::open(g, &cards, None);
        }
        NeowRewardType::HundredGold => {
            // GOLD_JINGLE: cosmetic
            abstract_player::gain_gold(g, 100);
        }
        NeowRewardType::OneRandomRareCard => {
            let Some(id) = crate::events::get_card_or_stop(g, CardRarity::Rare, Stream::NeowRng)
            else {
                return;
            };
            let c = crate::events::new_card(g, id);
            obtain_top_level(g, c);
        }
        NeowRewardType::RandomCommonRelic => {
            let r = abstract_dungeon::return_random_relic(g, RelicTier::Common);
            abstract_room::spawn_relic_and_obtain(g, r);
        }
        NeowRewardType::OneRareRelic => {
            let r = abstract_dungeon::return_random_relic(g, RelicTier::Rare);
            abstract_room::spawn_relic_and_obtain(g, r);
        }
        NeowRewardType::BossRelic => {
            let starter = g.player.relics[0].id;
            abstract_player::lose_relic(g, starter);
            let r = abstract_dungeon::return_random_relic(g, RelicTier::Boss);
            abstract_room::spawn_relic_and_obtain(g, r);
        }
        NeowRewardType::ThreeEnemyKill => {
            abstract_room::spawn_relic_and_obtain(g, Relic::make_copy(RelicId::NeowsBlessing));
        }
        NeowRewardType::TenPercentHpBonus => {
            creature::increase_max_hp(g, Creature::Player, hp_bonus, true);
        }
        NeowRewardType::ThreeCards => {
            let cards = reward_cards(g, false);
            card_reward_screen::open(g, &cards, None);
        }
        NeowRewardType::ThreeSmallPotions => {
            // POTION_1: cosmetic
            for _ in 0..3 {
                let p = potion_helper::get_random_potion(g);
                abstract_room::add_potion_object_to_rewards(g, p);
            }
            // Not Java: the card reward the setup draws is removed below unseen, its rarities
            // recorded as hidden (`crate::know`, `g.know.card_roll`).
            let hidden = crate::know::begin_hidden_card_draw(g);
            combat_reward_screen::open(g);
            // rewardPopOutTimer = 0.0F: readiness
            let remove =
                g.ui.combat_reward
                    .rewards
                    .iter()
                    .position(|it| it.ty == RewardType::Card);
            let mut unseen = 0;
            if let Some(j) = remove {
                unseen = g.ui.combat_reward.rewards.remove(j).cards.len();
            }
            crate::know::end_hidden_card_draw(g, hidden, unseen);
        }
        NeowRewardType::TwentyPercentHpBonus => {
            creature::increase_max_hp(g, Creature::Player, hp_bonus.wrapping_mul(2), true);
        }
        NeowRewardType::TwoFiftyGold => {
            // GOLD_JINGLE: cosmetic
            abstract_player::gain_gold(g, 250);
        }
    }
    // CardCrawlGame.metricData.addNeowData: metrics
}

/// `getColorlessRewardCards(rareOnly)` (J:neow/NeowReward.java:311-339): three cards, each
/// `rollRarity()` (`NeowEvent.rng.randomBoolean(0.33F)`, drawn even when `rareOnly`) mapped to
/// RARE when `rareOnly`, else COMMON to UNCOMMON (so RANDOM_COLORLESS deals three uncommons,
/// RANDOM_COLORLESS_2 three rares); then `AbstractDungeon.getColorlessCardFromPool(rarity)`
/// (`colorlessCardPool.getRandomCard(true, rarity)`: the cards of the rarity sorted by id, one
/// `cardRng.random(size - 1)`) redrawn while the library instance is already in the list
/// (`ArrayList.contains`: AbstractCard has no `equals`, so identity, the same id), then
/// `makeCopy()` each (arena cards).
///
/// `None` after stopping the episode where Java fails: the redraw loop never ends once every card
/// the rarity can give is in the list, and a rarity with none gives null (`makeCopy()` on it
/// throws). Only an O9 mask that leaves fewer than three colorless cards of the rarity gets
/// there (the full pool has 20 uncommons and 15 rares).
fn colorless_reward_cards(g: &mut Game, rare_only: bool) -> Option<Vec<CardRef>> {
    let mut ids = Vec::with_capacity(3);
    for _ in 0..3 {
        let rolled = if rng!(
            g,
            NeowRng.random_boolean_chance(0.33),
            site!("NeowReward#rollRarity")
        ) {
            CardRarity::Uncommon
        } else {
            CardRarity::Common
        };
        let rarity = if rare_only {
            CardRarity::Rare
        } else if rolled == CardRarity::Common {
            CardRarity::Uncommon
        } else {
            rolled
        };
        // The cards `getColorlessCardFromPool(rarity)` can give: those of the rarity (its RARE
        // case falls through to UNCOMMON's, which asks for `rarity` again: still RARE).
        let can_give = abstract_dungeon::card_pool(g, abstract_dungeon::CardPool::Colorless)
            .filter(|id| id.def().rarity == rarity)
            .count();
        if can_give <= ids.len() {
            crate::content_missing(
                g,
                "NeowReward.getColorlessRewardCards: fewer than three colorless cards of the rarity",
            );
            return None;
        }
        let draw = |g: &mut Game| {
            abstract_dungeon::get_colorless_card_from_pool(g, rarity).expect("a card to give")
        };
        let mut card = draw(g);
        while ids.contains(&card) {
            card = draw(g);
        }
        ids.push(card);
    }
    Some(
        ids.into_iter()
            .map(|id| crate::events::new_card(g, id))
            .collect(),
    )
}

/// `getRewardCards(rareOnly)` (:341-380): three cards, each `rollRarity()` (:382-384:
/// `NeowEvent.rng.randomBoolean(0.33F)` → UNCOMMON else COMMON; RARE when `rareOnly`) then
/// `getCard(rarity)` (:386-398: the pool's `getRandomCard(NeowEvent.rng)`) redrawn while the
/// library instance is already in the list (the same id), then `makeCopy()` each (arena cards).
fn reward_cards(g: &mut Game, rare_only: bool) -> Vec<CardRef> {
    let mut ids = Vec::with_capacity(3);
    for _ in 0..3 {
        let mut rarity = if rng!(
            g,
            NeowRng.random_boolean_chance(0.33),
            site!("NeowReward#rollRarity")
        ) {
            CardRarity::Uncommon
        } else {
            CardRarity::Common
        };
        if rare_only {
            rarity = CardRarity::Rare;
        }
        let Some(mut card) = crate::events::get_card_or_stop(g, rarity, Stream::NeowRng) else {
            return Vec::new();
        };
        while ids.contains(&card) {
            let Some(c) = crate::events::get_card_or_stop(g, rarity, Stream::NeowRng) else {
                return Vec::new();
            };
            card = c;
        }
        ids.push(card);
    }
    ids.into_iter()
        .map(|id| {
            let c = crate::helpers::card_library::get_card_make_copy_in(g, id);
            g.cards.push(c)
        })
        .collect()
}
