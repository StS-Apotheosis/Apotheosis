//! Java: com/megacrit/cardcrawl/shop/ShopScreen.java — the shop screen
//! (`AbstractDungeon.shopScreen`, one object per run, `Ui::shop_screen`): `init` (the stock's
//! prices on `merchantRng`, the relics and potions, the discounts; called by the merchant's
//! constructor), `open`, `update` (the purge card, the purge poll, the relic and potion slots,
//! the card click), the purchases (`purchaseCard` with the Courier's restock, `purchasePurge`),
//! the price helpers (`applyDiscount`, `getNewPrice`, `setPrice`, `rollRelicTier`) and the static
//! `purgeCard` (`purgeCost` is `Game::purge_cost`, `actualPurgeCost` [`ShopScreen::
//! actual_purge_cost`]). Every float site is javap-checked (`fmul` in float, then `f2i` or
//! `MathUtils.round`). The rug, the hand, the speech bubbles and their timers, the sale tag, card
//! positions and hover, the controller and touch-screen branches and `render` are display; the
//! merchant's lines draw on the unseeded cosmetic `MathUtils` (never a game stream). The rug's
//! slide (`rugY`) is readiness: the oracle waits for it before it reads the decision.
//!
//! **Clicks.** `input::apply_input` stores the agent's `opt i` as [`ShopScreen::click`]; the next
//! pass's [`update`] consumes it at the Java stage that reads the click (the purge card, the
//! relic and potion slots, the hovered card), as the other screens do (DESIGN §4.10).

use crate::cards::{Card, CardRef, abstract_card, card_group};
use crate::characters::abstract_player::{self, has_relic};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::{CardColor, CardRarity, CardType, CurrentScreen, RelicTier};
use crate::generated::ids::RelicId;
use crate::helpers::card_library;
use crate::num::jround;
use crate::relics;
use crate::screens::grid_select_screen;
use crate::shop::store_potion::{self, StorePotion};
use crate::shop::store_relic::{self, StoreRelic};
use crate::ui::{cancel_button, proceed_button};
use crate::vfx::fast_card_obtain_effect;
use crate::{rng, site};

/// `PURGE_COST_RAMP` (:80): what each purge adds to `purgeCost`.
pub const PURGE_COST_RAMP: i32 = 25;

/// A card on sale: the arena card (`coloredCards`/`colorlessCards` hold the card objects) and its
/// `AbstractCard.price`, an instance field only the shop reads (not a canonical card field: the
/// screen's record carries it, canonical_state.md §6 `ui.shop`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShopCard {
    pub card: CardRef,
    pub price: i32,
}

/// A click on the screen, injected by `input::apply_input` and consumed by the next [`update`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopClick {
    /// Card `i` of `coloredCards` followed by `colorlessCards` (its `hb.clicked`).
    Card(usize),
    /// `relics.get(j).relic.hb.clicked`.
    Relic(usize),
    /// `potions.get(j).potion.hb.clicked`.
    Potion(usize),
    /// The purge card's click (`purgeHovered && justReleasedClickLeft`).
    Purge,
}

/// `AbstractDungeon.shopScreen`: the fields game logic reads (:53-79). The merchant's lists
/// become the screen's at `init` (`this.coloredCards = coloredCards`: the same objects).
#[derive(Clone, Debug, PartialEq)]
pub struct ShopScreen {
    /// `coloredCards` (:53): a sold card leaves the list (with the Courier it is replaced in
    /// place).
    pub colored_cards: Vec<ShopCard>,
    /// `colorlessCards` (:54): empty under a mask whose colorless pool is empty (the merchant's
    /// skip, notes/archive/m3.review.md item 8).
    pub colorless_cards: Vec<ShopCard>,
    /// `relics` (:73): a sold slot leaves the list in the same `update` (`updateRelics`).
    pub relics: Vec<StoreRelic>,
    /// `potions` (:75): likewise (`updatePotions`).
    pub potions: Vec<StorePotion>,
    /// `purgeAvailable` (:77).
    pub purge_available: bool,
    /// The static `actualPurgeCost` (:79): the purge's price, from `purgeCost` and the relics.
    pub actual_purge_cost: i32,
    /// Not Java: the click injected at the current decision (module docs).
    pub click: Option<ShopClick>,
}

impl Default for ShopScreen {
    /// A new screen (the field initialisers): empty stock, `purgeAvailable = false`,
    /// `actualPurgeCost = 75` (the static's initialiser and `resetPurgeCost`, :208-211). Capacity
    /// for a full stock up front.
    fn default() -> Self {
        ShopScreen {
            colored_cards: Vec::with_capacity(5),
            colorless_cards: Vec::with_capacity(2),
            relics: Vec::with_capacity(3),
            potions: Vec::with_capacity(3),
            purge_available: false,
            actual_purge_cost: 75,
            click: None,
        }
    }
}

/// `AbstractCard.getPrice(rarity)` (J:cards/AbstractCard.java:2391-2410): COMMON 50, UNCOMMON 75,
/// RARE 150; BASIC and SPECIAL 9999, CURSE and the default 0 (the "why we sellin'" logs).
pub fn card_price(rarity: CardRarity) -> i32 {
    match rarity {
        CardRarity::Basic | CardRarity::Special => 9999,
        CardRarity::Curse => 0,
        CardRarity::Common => 50,
        CardRarity::Uncommon => 75,
        CardRarity::Rare => 150,
    }
}

/// Every relic's `onPreviewObtainCard(c)`, in list order (an enhanced for).
fn preview_obtain_card(g: &mut Game, c: CardRef) {
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::on_preview_obtain_card(g, i, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}

/// `AbstractDungeon.getCardFromPool(AbstractDungeon.rollRarity(), ty, use_rng).makeCopy()`: the
/// rarity roll (cardRng), the pool draw ([`abstract_dungeon::get_card_from_pool`]), then a new
/// copy (its ids taken now, as Java's `makeCopy` does even for a copy the caller then rejects).
/// `None` when the episode stops: no card of the type (Java's null, then a
/// `NullPointerException`: only an O9 mask can empty the pools), or an unported card.
pub(crate) fn roll_card_copy(g: &mut Game, ty: CardType, use_rng: bool) -> Option<Card> {
    let rarity = abstract_dungeon::roll_rarity(g);
    let Some(id) = abstract_dungeon::get_card_from_pool(g, rarity, ty, use_rng) else {
        crate::content_missing(g, "getCardFromPool: no card of the type (the masked pools)");
        return None;
    };
    if !abstract_card::is_implemented(id) {
        crate::content_missing(g, id.java_id());
        return None;
    }
    Some(card_library::get_card_make_copy_in(g, id))
}

/// `AbstractDungeon.getColorlessCardFromPool(rarity).makeCopy()` (cardRng). `None` when the
/// episode stops: no card of the rarity (Java's null and `NullPointerException`; a mask that
/// leaves the colorless pool partly filled), or an unported card (the colorless cards are track
/// X's: under exact content every shop stops here until they land, notes/archive/m3.review.md item 8).
pub(crate) fn colorless_card_copy(g: &mut Game, rarity: CardRarity) -> Option<Card> {
    let Some(id) = abstract_dungeon::get_colorless_card_from_pool(g, rarity) else {
        crate::content_missing(g, "getColorlessCardFromPool: no card of the rarity");
        return None;
    };
    if !abstract_card::is_implemented(id) {
        crate::content_missing(g, id.java_id());
        return None;
    }
    Some(card_library::get_card_make_copy_in(g, id))
}

/// `init(coloredCards, colorlessCards)` (:108-206): the idle messages and images (display), the
/// merchant's lists, `initCards()`, `initRelics()`, `initPotions()`, `purgeAvailable = true`
/// (the purge card's position: display), `actualPurgeCost = purgeCost`, then the discounts:
/// A16 ×1.1 (not the purge), the Courier ×0.8, Membership Card ×0.5, Smiling Mask's purge at 50.
pub fn init(g: &mut Game, colored_cards: &[CardRef], colorless_cards: &[CardRef]) {
    let s = &mut g.ui.shop_screen;
    s.colored_cards.clear();
    s.colorless_cards.clear();
    s.colored_cards.extend(
        colored_cards
            .iter()
            .map(|&card| ShopCard { card, price: 0 }),
    );
    s.colorless_cards.extend(
        colorless_cards
            .iter()
            .map(|&card| ShopCard { card, price: 0 }),
    );
    init_cards(g);
    init_relics(g);
    init_potions(g);
    g.ui.shop_screen.purge_available = true;
    // purgeCardY, purgeCardX, purgeCardScale: display
    g.ui.shop_screen.actual_purge_cost = g.purge_cost;
    if g.ascension_level >= 16 {
        apply_discount(g, 1.1, false);
    }
    if has_relic(g, RelicId::TheCourier) {
        apply_discount(g, 0.8, true);
    }
    if has_relic(g, RelicId::MembershipCard) {
        apply_discount(g, 0.5, true);
    }
    if has_relic(g, RelicId::SmilingMask) {
        g.ui.shop_screen.actual_purge_cost = 50;
    }
}

/// `initCards()` (:213-246): each colored card's price `(int)(getPrice(rarity) *
/// merchantRng.random(0.9F, 1.1F))` and every relic's `onPreviewObtainCard`; each colorless
/// card's the same with `* 1.2F` before the truncation; then the sale: `coloredCards.get(
/// merchantRng.random(0, 4)).price /= 2` (the `OnSaleTag` and the positions: display).
fn init_cards(g: &mut Game) {
    // tmp, padX: positions
    for i in 0..g.ui.shop_screen.colored_cards.len() {
        let c = g.ui.shop_screen.colored_cards[i].card;
        let base = card_price(g.cards[c].def().rarity) as f32;
        let tmp_price = base
            * rng!(
                g,
                MerchantRng.random_f_between(0.9, 1.1),
                site!("ShopScreen#initCards")
            );
        g.ui.shop_screen.colored_cards[i].price = tmp_price as i32;
        // current_x, target_x: display
        preview_obtain_card(g, c);
    }
    for i in 0..g.ui.shop_screen.colorless_cards.len() {
        let c = g.ui.shop_screen.colorless_cards[i].card;
        let base = card_price(g.cards[c].def().rarity) as f32;
        let mut tmp_price = base
            * rng!(
                g,
                MerchantRng.random_f_between(0.9, 1.1),
                site!("ShopScreen#initCards")
            );
        tmp_price *= 1.2;
        g.ui.shop_screen.colorless_cards[i].price = tmp_price as i32;
        preview_obtain_card(g, c);
    }
    let k = rng!(
        g,
        MerchantRng.random_range(0, 4),
        site!("ShopScreen#initCards")
    );
    let sale = &mut g.ui.shop_screen.colored_cards[k as usize];
    sale.price /= 2;
    // saleTag = new OnSaleTag(saleCard), setStartingCardPositions(): display
}

/// The static `purgeCard()` (:248-263): `loseGold(actualPurgeCost)` (in the shop: the
/// `onSpendGold` hooks), `purgeCost += 25`, `actualPurgeCost = purgeCost`, then Smiling Mask's 50
/// (its `stopPulse`: the glow) or the Courier's and Membership Card's discounts
/// (`MathUtils.round(purgeCost * 0.8F * 0.5F)`, both multiplications in float). The sound is
/// display.
pub fn purge_card(g: &mut Game) {
    let cost = g.ui.shop_screen.actual_purge_cost;
    abstract_player::lose_gold(g, cost);
    g.purge_cost = g.purge_cost.wrapping_add(PURGE_COST_RAMP);
    g.ui.shop_screen.actual_purge_cost = g.purge_cost;
    let has_the_courier = has_relic(g, RelicId::TheCourier);
    let has_the_card = has_relic(g, RelicId::MembershipCard);
    let pc = g.purge_cost as f32;
    if has_relic(g, RelicId::SmilingMask) {
        g.ui.shop_screen.actual_purge_cost = 50;
        // getRelic("Smiling Mask").stopPulse(): the glow
    } else if has_the_courier && has_the_card {
        g.ui.shop_screen.actual_purge_cost = jround(pc * 0.8 * 0.5);
    } else if has_the_courier {
        g.ui.shop_screen.actual_purge_cost = jround(pc * 0.8);
    } else if has_the_card {
        g.ui.shop_screen.actual_purge_cost = jround(pc * 0.5);
    }
}

/// `updatePurge()` (:265-278), also `ShopRoom.updatePurge()` (J:rooms/ShopRoom.java:59-72, the
/// same body): a non-empty grid selection is a purge (whatever grid made it, V9; the bottled
/// relics' polls consume theirs first, DESIGN §4.10): `purgeCard()`, each selected card's
/// `masterDeck.removeCard` (its `onMasterDeckChange` hooks; the metrics and `PurgeCardEffect`
/// are display), the selection cleared, `purgeAvailable = false`. The selection is master-deck
/// indices in selection order; each removal shifts the later ones (Java removes by identity).
pub fn update_purge(g: &mut Game) {
    debug_assert!(
        g.ui.grid.selected.is_empty(),
        "a pile grid's selection outside combat"
    );
    if g.ui.grid.deck_selected.is_empty() {
        return;
    }
    purge_card(g);
    let mut sel = std::mem::take(&mut g.ui.grid.deck_selected);
    for k in 0..sel.len() {
        let idx = sel[k];
        // metricData.addPurgedItem, topLevelEffects.add(new PurgeCardEffect(…)): display
        card_group::remove_from_master_deck(g, idx);
        for later in &mut sel[k + 1..] {
            if *later > idx {
                *later -= 1;
            }
        }
    }
    sel.clear();
    g.ui.grid.deck_selected = sel;
    g.ui.shop_screen.purge_available = false;
}

/// `applyDiscount(multiplier, affectPurge)` (:316-338): every relic's, potion's and card's price
/// `MathUtils.round(price * multiplier)` (float), then `actualPurgeCost` 50 with Smiling Mask,
/// else `MathUtils.round(purgeCost * multiplier)` when `affectPurge`.
pub fn apply_discount(g: &mut Game, multiplier: f32, affect_purge: bool) {
    let s = &mut g.ui.shop_screen;
    for r in &mut s.relics {
        r.price = jround(r.price as f32 * multiplier);
    }
    for p in &mut s.potions {
        p.price = jround(p.price as f32 * multiplier);
    }
    for c in &mut s.colored_cards {
        c.price = jround(c.price as f32 * multiplier);
    }
    for c in &mut s.colorless_cards {
        c.price = jround(c.price as f32 * multiplier);
    }
    if has_relic(g, RelicId::SmilingMask) {
        g.ui.shop_screen.actual_purge_cost = 50;
    } else if affect_purge {
        g.ui.shop_screen.actual_purge_cost = jround(g.purge_cost as f32 * multiplier);
    }
}

/// `initRelics()` (:340-359): three slots, the first two `returnRandomRelicEnd(rollRelicTier())`
/// (the tier on merchantRng; the relic popped from the back of its pool, no RNG), the third
/// `returnRandomRelicEnd(SHOP)`; each slot's price `MathUtils.round(price *
/// merchantRng.random(0.95F, 1.05F))` (`Settings.isDailyRun` is false).
fn init_relics(g: &mut Game) {
    g.ui.shop_screen.relics.clear();
    for i in 0..3 {
        let temp_relic = if i != 2 {
            let tier = roll_relic_tier(g);
            abstract_dungeon::return_random_relic_end(g, tier)
        } else {
            abstract_dungeon::return_random_relic_end(g, RelicTier::Shop)
        };
        let mut relic = store_relic::new(temp_relic);
        relic.price = jround(
            relic.price as f32
                * rng!(
                    g,
                    MerchantRng.random_f_between(0.95, 1.05),
                    site!("ShopScreen#initRelics")
                ),
        );
        g.ui.shop_screen.relics.push(relic);
    }
}

/// `initPotions()` (:361-373): three slots of `returnRandomPotion()` (potionRng), each price
/// `MathUtils.round(price * merchantRng.random(0.95F, 1.05F))`.
fn init_potions(g: &mut Game) {
    g.ui.shop_screen.potions.clear();
    for _ in 0..3 {
        let p = abstract_dungeon::return_random_potion(g, false);
        let mut potion = store_potion::new(p);
        potion.price = jround(
            potion.price as f32
                * rng!(
                    g,
                    MerchantRng.random_f_between(0.95, 1.05),
                    site!("ShopScreen#initPotions")
                ),
        );
        g.ui.shop_screen.potions.push(potion);
    }
}

/// `getNewPrice(price)`'s body (:375-407): `MathUtils.round(price * merchantRng.random(0.95F,
/// 1.05F))`, then the Courier's ×0.8 and Membership Card's ×0.5 (`applyDiscountToRelic`, each
/// rounded).
fn new_price(g: &mut Game, price: i32) -> i32 {
    let mut ret_val = jround(
        price as f32
            * rng!(
                g,
                MerchantRng.random_f_between(0.95, 1.05),
                site!("ShopScreen#getNewPrice")
            ),
    );
    if has_relic(g, RelicId::TheCourier) {
        ret_val = apply_discount_to_relic(ret_val, 0.8);
    }
    if has_relic(g, RelicId::MembershipCard) {
        ret_val = apply_discount_to_relic(ret_val, 0.5);
    }
    ret_val
}

/// `getNewPrice(StoreRelic r)` (:375-390) for `relics[j]`.
pub fn get_new_price_relic(g: &mut Game, j: usize) {
    let price = g.ui.shop_screen.relics[j].price;
    g.ui.shop_screen.relics[j].price = new_price(g, price);
}

/// `getNewPrice(StorePotion r)` (:392-407) for `potions[j]`.
pub fn get_new_price_potion(g: &mut Game, j: usize) {
    let price = g.ui.shop_screen.potions[j].price;
    g.ui.shop_screen.potions[j].price = new_price(g, price);
}

/// `applyDiscountToRelic(price, multiplier)` (:409-411).
fn apply_discount_to_relic(price: i32, multiplier: f32) -> i32 {
    jround(price as f32 * multiplier)
}

/// The static `rollRelicTier()` (:413-421): `merchantRng.random(99)` (logged): below 48 COMMON,
/// below 82 UNCOMMON, else RARE.
pub fn roll_relic_tier(g: &mut Game) -> RelicTier {
    let roll = rng!(g, MerchantRng.random(99), site!("ShopScreen#rollRelicTier"));
    // logger.info("ROLL " + roll)
    if roll < 48 {
        RelicTier::Common
    } else if roll < 82 {
        RelicTier::Uncommon
    } else {
        RelicTier::Rare
    }
}

/// `open()` (:446-492): `isScreenUp = true`, `screen = SHOP`, Proceed hidden, the overlay cancel
/// button shown ("Leave": `skip`). `resetTouchscreenVars`, the sound, the card and purge
/// positions, the relics' and potions' `hide()`, the rug, the hand, the speech, the black screen
/// are display; `markCardAsSeen`/`markRelicAsSeen` are profile; the Hoarder mod is off.
pub fn open(g: &mut Game) {
    g.ui.is_screen_up = true;
    g.ui.screen = CurrentScreen::Shop;
    proceed_button::hide(g);
    cancel_button::show(g);
    // Not Java: the stock is public from here on (`Shop::screen_opened`); its first showing is
    // a read of what the determinizer resamples (`crate::world`).
    if g.room.shop.is_some_and(|s| !s.screen_opened) {
        crate::world::mark(g, crate::world::WorldRead::ShopStock);
    }
    if let Some(s) = g.room.shop.as_mut() {
        s.screen_opened = true;
    }
}

/// `update()` (:505-604) on the pass's click: the touch-screen branch is off; the hand timer,
/// `f_effect`, `somethingHovered` and `updateControllerInput()` are display or input; then
/// `updatePurgeCard()` (the purge click), `updatePurge()` (the selection poll), `updateRelics()`
/// and `updatePotions()` (their clicks); `updateRug()`, `updateSpeech()`, `updateCards()` and
/// `updateHand()` are display (the speech's timers draw on the unseeded `MathUtils`); last the
/// hovered card's click → `purchaseCard`.
pub fn update(g: &mut Game) {
    let click = g.ui.shop_screen.click.take();
    update_purge_card(g, click == Some(ShopClick::Purge));
    update_purge(g);
    update_relics(g, click);
    update_potions(g, click);
    if g.error.is_some() {
        return;
    }
    // hoveredCard: the right-click pop-up is display; `hb.clicked` → purchaseCard (the
    // touch-screen branch is off).
    if let Some(ShopClick::Card(i)) = click {
        purchase_card(g, i);
    }
}

/// `purchaseCard(hoveredCard)` (:606-663) on card `i` of `coloredCards` + `colorlessCards`: with
/// enough gold, a `FastCardObtainEffect` on it into `topLevelEffects` (IMMEDIATE: the obtain
/// completes in this pass's effects stage), `loseGold(price)`, then the card leaves its list, or
/// with the Courier a new card takes its place: a colorless card for a colorless one (RARE when
/// `merchantRng.random() < colorlessRareChance`, else UNCOMMON; `getColorlessCardFromPool`), else
/// `getCardFromPool(rollRarity(), type, false)` (the pick on R-COURIER's `logic_unseeded`,
/// DESIGN §4.12) redrawn while colorless; the relics' `onPreviewObtainCard` and `setPrice`.
/// Metrics, sounds, positions, the merchant's lines and their timers are display.
fn purchase_card(g: &mut Game, i: usize) {
    let n_colored = g.ui.shop_screen.colored_cards.len();
    let sc = if i < n_colored {
        g.ui.shop_screen.colored_cards[i]
    } else {
        g.ui.shop_screen.colorless_cards[i - n_colored]
    };
    let hovered = sc.card;
    if g.player.c.gold < sc.price {
        // speechTimer = MathUtils.random(40.0F, 60.0F), playCantBuySfx, createSpeech: display
        return;
    }
    // metricData.addShopPurchaseData: metrics
    let e = fast_card_obtain_effect::new(g, hovered);
    g.fx.top_level.push(e);
    abstract_player::lose_gold(g, sc.price);
    // SHOP_PURCHASE sound: display
    if !has_relic(g, RelicId::TheCourier) {
        // `coloredCards.remove(hoveredCard)`, `colorlessCards.remove(hoveredCard)`: by identity.
        let s = &mut g.ui.shop_screen;
        if let Some(k) = s.colored_cards.iter().position(|x| x.card == hovered) {
            s.colored_cards.remove(k);
        }
        if let Some(k) = s.colorless_cards.iter().position(|x| x.card == hovered) {
            s.colorless_cards.remove(k);
        }
    } else if abstract_card::color(g.cards[hovered].id) == CardColor::Colorless {
        let mut temp_rarity = CardRarity::Uncommon;
        if rng!(g, MerchantRng.random_f(), site!("ShopScreen#purchaseCard"))
            < g.chances.colorless_rare
        {
            temp_rarity = CardRarity::Rare;
        }
        let Some(card) = colorless_card_copy(g, temp_rarity) else {
            return;
        };
        let c = g.cards.push(card);
        preview_obtain_card(g, c);
        // current_x/y, target_x/y: display
        let price = set_price(g, c);
        let s = &mut g.ui.shop_screen;
        let k = s
            .colorless_cards
            .iter()
            .position(|x| x.card == hovered)
            .expect("indexOf: the bought card is still listed");
        s.colorless_cards[k] = ShopCard { card: c, price };
    } else {
        let ty = g.cards[hovered].card_type();
        let Some(mut card) = roll_card_copy(g, ty, false) else {
            return;
        };
        while abstract_card::color(card.id) == CardColor::Colorless {
            let Some(next) = roll_card_copy(g, ty, false) else {
                return;
            };
            card = next;
        }
        let c = g.cards.push(card);
        preview_obtain_card(g, c);
        let price = set_price(g, c);
        let s = &mut g.ui.shop_screen;
        let k = s
            .colored_cards
            .iter()
            .position(|x| x.card == hovered)
            .expect("indexOf: the bought card is still listed");
        s.colored_cards[k] = ShopCard { card: c, price };
    }
    // var6 = null; justClickedLeft = false; notHoveredTimer = 1.0F; speechTimer =
    // MathUtils.random(40.0F, 60.0F); playBuySfx(); createSpeech(getBuyMsg()): input and display
}

/// `setPrice(card)` (:681-696): `getPrice(rarity) * merchantRng.random(0.9F, 1.1F)`, ×1.2 for a
/// colorless card, ×0.8 with the Courier, ×0.5 with Membership Card (each in float), truncated.
fn set_price(g: &mut Game, c: CardRef) -> i32 {
    let base = card_price(g.cards[c].def().rarity) as f32;
    let mut tmp_price = base
        * rng!(
            g,
            MerchantRng.random_f_between(0.9, 1.1),
            site!("ShopScreen#setPrice")
        );
    if abstract_card::color(g.cards[c].id) == CardColor::Colorless {
        tmp_price *= 1.2;
    }
    if has_relic(g, RelicId::TheCourier) {
        tmp_price *= 0.8;
    }
    if has_relic(g, RelicId::MembershipCard) {
        tmp_price *= 0.5;
    }
    tmp_price as i32
}

/// `updatePurgeCard()` (:969-1013): while `purgeAvailable`, the purge card's click →
/// `purchasePurge()`. The card's position and scale, the hover test (the click's), the hand and
/// the tip are display.
fn update_purge_card(g: &mut Game, clicked: bool) {
    // purgeCardX, purgeCardY: display
    if g.ui.shop_screen.purge_available && clicked {
        // CInputActionSet.select.unpress(): input; Settings.isTouchScreen is false.
        purchase_purge(g);
    }
}

/// `purchasePurge()` (:1015-1025): with enough gold, `previousScreen = SHOP` and the purge grid:
/// `gridSelectScreen.open(getGroupWithoutBottledCards(masterDeck.getPurgeableCards()), 1, …,
/// forUpgrade false, forTransform false, canCancel true, forPurge true)`; its selection is
/// consumed by [`update_purge`] once the grid closes back to the shop. `purgeHovered = false`
/// and the not-enough-gold lines are input and display.
fn purchase_purge(g: &mut Game) {
    if g.player.c.gold >= g.ui.shop_screen.actual_purge_cost {
        g.ui.previous_screen = Some(CurrentScreen::Shop);
        let purgeable = card_group::master_deck_purgeable(g);
        let group = card_group::without_bottled_cards(g, &purgeable);
        grid_select_screen::open_master_deck(g, group, 1, false, false, true, true);
    }
    // else playCantBuySfx(), createSpeech(getCantBuyMsg()): display
}

/// `updateRelics()` (:1027-1043): each slot's `update` (its click), and the first slot found
/// purchased leaves the list (`i.remove(); break`).
fn update_relics(g: &mut Game, click: Option<ShopClick>) {
    let mut j = 0;
    while j < g.ui.shop_screen.relics.len() {
        store_relic::update(g, j, click == Some(ShopClick::Relic(j)));
        if g.error.is_some() {
            return;
        }
        if g.ui.shop_screen.relics[j].is_purchased {
            g.ui.shop_screen.relics.remove(j);
            break;
        }
        j += 1;
    }
}

/// `updatePotions()` (:1045-1061): as [`update_relics`] for the potion slots.
fn update_potions(g: &mut Game, click: Option<ShopClick>) {
    let mut j = 0;
    while j < g.ui.shop_screen.potions.len() {
        store_potion::update(g, j, click == Some(ShopClick::Potion(j)));
        if g.error.is_some() {
            return;
        }
        if g.ui.shop_screen.potions[j].is_purchased {
            g.ui.shop_screen.potions.remove(j);
            break;
        }
        j += 1;
    }
}

/// The SHOP screen's purchase inputs as the oracle enumerates them (`Decisions.shop`,
/// java/oracle/src/sts/oracle/Decisions.java): `opt i` over the colored then colorless cards,
/// the relic slots, the potion slots, then the purge, `i` counting every listed entry whether
/// it is offered or not; a card when its price is at most the gold, a relic slot when also not
/// purchased and not Prismatic Shard ([`never_bought`]), a potion slot when also a potion slot
/// is empty or Sozu is held (Sozu's purchase does nothing, but the oracle offers it), the purge
/// while `purgeAvailable`, affordable, with a purgeable master-deck card. `push(i, click)`;
/// `skip` (the overlay cancel button) is the caller's.
pub fn legal(g: &Game, mut push: impl FnMut(usize, ShopClick)) {
    let s = &g.ui.shop_screen;
    let gold = g.player.c.gold;
    let mut i = 0;
    for c in s.colored_cards.iter().chain(&s.colorless_cards) {
        let idx = i;
        i += 1;
        if gold < c.price {
            continue;
        }
        push(idx, ShopClick::Card(idx));
    }
    for (j, r) in s.relics.iter().enumerate() {
        let idx = i;
        i += 1;
        if gold < r.price || r.is_purchased || never_bought(r.relic.id) {
            continue;
        }
        push(idx, ShopClick::Relic(j));
    }
    let room_for_potion =
        g.player.potions.iter().any(Option::is_none) || has_relic(g, RelicId::Sozu);
    for (j, p) in s.potions.iter().enumerate() {
        let idx = i;
        i += 1;
        if gold < p.price || p.is_purchased || !room_for_potion {
            continue;
        }
        push(idx, ShopClick::Potion(j));
    }
    let purge = i;
    if s.purge_available
        && gold >= s.actual_purge_cost
        && g.player.master_deck.iter().any(card_group::is_purgeable)
    {
        push(purge, ShopClick::Purge);
    }
}

/// R-SHARD (the user, 2026-10-07; DESIGN §6 item 8, docs/DEVIATIONS.md §8): a shop relic whose
/// purchase is never legal, on both engines (the oracle's `Decisions.shop` skips it alike,
/// `Decisions.NEVER_BOUGHT`): Prismatic Shard. It stays in the shop pool and the shop's third
/// slot draws it as in the game (`initRelics`' `returnRandomRelicEnd(SHOP)`,
/// J:shop/ShopScreen.java:349, the only draw of a SHOP-tier relic), so every pool and stream is
/// the unmodified game's, but its any-color card rewards are out of scope (its class stays
/// unported). Its slot keeps its `opt i` index and its row in the observation; nothing else can
/// buy it (the Courier restocks on `rollRelicTier`, never SHOP, J:shop/StoreRelic.java:111-115).
pub fn never_bought(id: RelicId) -> bool {
    id == RelicId::PrismaticShard
}
