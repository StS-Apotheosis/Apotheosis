//! Java: com/megacrit/cardcrawl/shop/StoreRelic.java — one of the shop's three relic slots: the
//! relic, its price and `isPurchased`; the click buys it (`purchaseRelic`, :82-125). The slot's
//! position (`slot`, `currentX/Y`, the hitbox), the hover scale, the relic pop-up and `render`
//! are display; the touch-screen branch is off (`Settings.isTouchScreen`).

use crate::characters::abstract_player::{self, has_relic};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::{self, Relic};
use crate::shop::shop_screen;

/// A `StoreRelic` (:20-37): `relic` (never null: `returnRandomRelicEnd` always gives one, and
/// the constructor reads its price), `price`, `isPurchased`. `slot` and the `shopScreen`
/// back-reference only place it on the rug (display).
#[derive(Clone, Debug, PartialEq)]
pub struct StoreRelic {
    pub relic: Relic,
    pub price: i32,
    pub is_purchased: bool,
}

/// `new StoreRelic(relic, slot, screenRef)` (:32-37): `price = relic.getPrice()`.
pub fn new(relic: Relic) -> StoreRelic {
    let price = get_price(&relic);
    StoreRelic {
        relic,
        price,
        is_purchased: false,
    }
}

/// `AbstractRelic.getPrice()` (J:relics/AbstractRelic.java:170-191), by the relic's tier: no
/// relic class overrides it.
pub fn get_price(r: &Relic) -> i32 {
    use crate::generated::enums::RelicTier;
    match r.id.def().tier {
        RelicTier::Starter => 300,
        RelicTier::Common => 150,
        RelicTier::Uncommon => 250,
        RelicTier::Rare => 300,
        RelicTier::Shop => 150,
        RelicTier::Special => 400,
        RelicTier::Boss => 999,
        RelicTier::Deprecated => -1,
    }
}

/// `update(rugY)` (:39-80) of `relics[j]` with the pass's click on it: the position, hover and
/// pop-up are display; `relic.hb.clicked` → `purchaseRelic()`.
pub fn update(g: &mut Game, j: usize, clicked: bool) {
    // relic != null: always (the struct docs). The !isPurchased block: positions and hover.
    if clicked {
        // hb.clicked = false; Settings.isTouchScreen is false.
        purchase_relic(g, j);
    }
}

/// `purchaseRelic()` (:82-125): with enough gold, `loseGold(price)` (the shop's `onSpendGold`
/// hooks), the relic added to the room's `relics` and `instantObtain(p, relics.size(), true)`
/// (its `onEquip` runs now: a screen it opens nests under the shop, `previousScreen = SHOP`,
/// DESIGN §6 item 8), Membership Card's and Smiling Mask's own discounts, the new relic's
/// `onPreviewObtainCard` on every card on sale; then the slot is sold out, or with the Courier
/// (held, or the relic bought) restocked: `returnRandomRelicEnd(rollRelicTier())` redrawn while
/// it is Old Coin, Smiling Mask, Maw Bank or the Courier, its own price, `getNewPrice`. The
/// sound, metrics, `flash`, the merchant's line and the not-enough-gold branch are display.
pub fn purchase_relic(g: &mut Game, j: usize) {
    let price = g.ui.shop_screen.relics[j].price;
    if g.player.c.gold < price {
        // playCantBuySfx, createSpeech(getCantBuyMsg()): display (the unseeded MathUtils)
        return;
    }
    abstract_player::lose_gold(g, price);
    // SHOP_PURCHASE sound, metricData.addShopPurchaseData: display and metrics
    let relic = g.ui.shop_screen.relics[j].relic.clone();
    let id = relic.id;
    // `getCurrRoom().relics.add(this.relic)` precedes `instantObtain`: the room's list holds the
    // relic's index in `player.relics`, the one `instantObtain(p, relics.size(), true)` appends
    // at. A duplicate Circlet is dropped there (`discarded`): Java's room list then holds the
    // discarded object, whose `update()` at the next `updateObjects` changes nothing, so it is
    // not added here.
    let slot = g.player.relics.len();
    let dropped = id == RelicId::Circlet && has_relic(g, RelicId::Circlet);
    if !dropped {
        g.room.relics.push(slot);
    }
    relics::instant_obtain_at(g, relic, slot, true);
    if g.error.is_some() {
        // The episode stopped in the obtain (an unported relic's `onEquip`): no index into
        // `player.relics` may dangle in the room's list.
        let n = g.player.relics.len();
        g.room.relics.retain(|&i| i < n);
        return;
    }
    // relic.flash(): display
    if id == RelicId::MembershipCard {
        shop_screen::apply_discount(g, 0.5, true);
    }
    if id == RelicId::SmilingMask {
        g.ui.shop_screen.actual_purge_cost = 50;
    }
    if !dropped && g.error.is_none() {
        // `this.relic.onPreviewObtainCard(c)` for the colored, then the colorless cards: the
        // bought relic's hook (the eggs), at its index in `player.relics`. A dropped Circlet's
        // hook is the base's (nothing).
        let n = g.ui.shop_screen.colored_cards.len();
        for k in 0..n {
            let c = g.ui.shop_screen.colored_cards[k].card;
            relics::on_preview_obtain_card(g, slot, c);
        }
        let n = g.ui.shop_screen.colorless_cards.len();
        for k in 0..n {
            let c = g.ui.shop_screen.colorless_cards[k].card;
            relics::on_preview_obtain_card(g, slot, c);
        }
    }
    // playBuySfx(), createSpeech(getBuyMsg()): display (the unseeded MathUtils)
    if id != RelicId::TheCourier && !has_relic(g, RelicId::TheCourier) {
        g.ui.shop_screen.relics[j].is_purchased = true;
    } else {
        let tier = shop_screen::roll_relic_tier(g);
        let mut temp_relic = abstract_dungeon::return_random_relic_end(g, tier);
        // This redraw loop is dead in a shop (the four relics' `canSpawn` is false in a
        // ShopRoom, so `returnEndRandomRelicKey`'s own retry, which records the reject for the
        // determinizer, always runs first): it records nothing.
        while matches!(
            temp_relic.id,
            RelicId::OldCoin | RelicId::SmilingMask | RelicId::MawBank | RelicId::TheCourier
        ) {
            let tier = shop_screen::roll_relic_tier(g);
            temp_relic = abstract_dungeon::return_random_relic_end(g, tier);
        }
        let price = get_price(&temp_relic);
        let s = &mut g.ui.shop_screen.relics[j];
        s.relic = temp_relic;
        s.price = price;
        shop_screen::get_new_price_relic(g, j);
    }
}
