//! Java: com/megacrit/cardcrawl/shop/StorePotion.java — one of the shop's three potion slots:
//! the potion, its price and `isPurchased`; the click buys it (`purchasePotion`, :71-100). The
//! slot's position (`slot`, `posX/Y`, the hitbox), the hover and `render` are display; the
//! touch-screen branch is off.

use crate::characters::abstract_player::{self, has_relic};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::PotionRarity;
use crate::generated::ids::RelicId;
use crate::potions::Potion;
use crate::shop::shop_screen;

/// A `StorePotion` (:18-35): `potion` (never null: `returnRandomPotion` always gives one, and the
/// constructor reads its price), `price`, `isPurchased`. `slot` and the `shopScreen`
/// back-reference only place it on the rug (display).
#[derive(Clone, Debug, PartialEq)]
pub struct StorePotion {
    pub potion: Potion,
    pub price: i32,
    pub is_purchased: bool,
}

/// `new StorePotion(potion, slot, screenRef)` (:30-35): `price = potion.getPrice()`.
pub fn new(potion: Potion) -> StorePotion {
    let price = get_price(&potion);
    StorePotion {
        potion,
        price,
        is_purchased: false,
    }
}

/// `AbstractPotion.getPrice()` (J:potions/AbstractPotion.java:364-375), by the potion's rarity:
/// COMMON 50, UNCOMMON 75, RARE 100, else 999. No potion class overrides it.
pub fn get_price(p: &Potion) -> i32 {
    match p.id.def().rarity {
        PotionRarity::Common => 50,
        PotionRarity::Uncommon => 75,
        PotionRarity::Rare => 100,
        PotionRarity::Placeholder => 999,
    }
}

/// `update(rugY)` (:37-69) of `potions[j]` with the pass's click on it: the position and hover
/// are display; `potion.hb.clicked` → `purchasePotion()`.
pub fn update(g: &mut Game, j: usize, clicked: bool) {
    if clicked {
        // hb.clicked = false; Settings.isTouchScreen is false.
        purchase_potion(g, j);
    }
}

/// `purchasePotion()` (:71-100): with Sozu nothing happens (`flash`: display; the oracle offers
/// the click anyway, `Decisions.shop`); else with enough gold and a slot taken by
/// `obtainPotion(potion)`, `loseGold(price)` (the shop's `onSpendGold` hooks), then the slot is
/// sold out, or with the Courier restocked: `returnRandomPotion()` (potionRng), its price,
/// `getNewPrice`. The sounds, metrics, the merchant's lines and the top panel's red flash are
/// display.
pub fn purchase_potion(g: &mut Game, j: usize) {
    if has_relic(g, RelicId::Sozu) {
        // getRelic("Sozu").flash(): display
        return;
    }
    let price = g.ui.shop_screen.potions[j].price;
    if g.player.c.gold < price {
        // playCantBuySfx, createSpeech(getCantBuyMsg()): display
        return;
    }
    let potion = g.ui.shop_screen.potions[j].potion.clone();
    if abstract_player::obtain_potion(g, potion) {
        abstract_player::lose_gold(g, price);
        // sound, metrics, playBuySfx, createSpeech: display
        if has_relic(g, RelicId::TheCourier) {
            let p = abstract_dungeon::return_random_potion(g, false);
            let price = get_price(&p);
            let s = &mut g.ui.shop_screen.potions[j];
            s.potion = p;
            s.price = price;
            shop_screen::get_new_price_potion(g, j);
        } else {
            g.ui.shop_screen.potions[j].is_purchased = true;
        }
        // return
    } else {
        // createSpeech(TEXT[0]), topPanel.flashRed(): display
    }
}
