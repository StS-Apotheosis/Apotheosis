//! Java: com/megacrit/cardcrawl/shop/ — the merchant (`Merchant`: the stock's cards), the shop
//! screen (`ShopScreen`, `AbstractDungeon.shopScreen`: prices, purchases, the purge) and its
//! relic and potion slots (`StoreRelic`, `StorePotion`). The room is `rooms::shop_room`. The
//! speech bubbles, the sale tag, the merchant's animation and hand, `ShopSpeechBubble` and
//! `OnSaleTag` are display (DESIGN §6 item 8).

pub mod merchant;
pub mod shop_screen;
pub mod store_potion;
pub mod store_relic;
