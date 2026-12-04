//! Java: com/megacrit/cardcrawl/rooms/ShopRoom.java — the shop room: the constructor is
//! `Room::shop_room` (`phase = COMPLETE`, `merchant = null`, the shop's card-rarity chances 9 and
//! 37); `onPlayerEntry` builds the merchant (its constructor rolls the stock and initialises the
//! shop screen, `shop::merchant`); `update` runs `super.update()`, the merchant (its click opens
//! the screen) and `updatePurge()`; `getCardRarity(roll)` skips the relics' alterations. The music,
//! the Proceed label, `render` and `dispose` (the merchant's animation) are display.

use crate::game::Game;
use crate::generated::enums::CardRarity;
use crate::rooms::abstract_room;
use crate::shop::merchant::{self, Merchant};
use crate::shop::shop_screen;

/// `ShopRoom`'s own state (:17-18): `shopRarityBonus` (6; read by nothing in the game) and
/// `merchant` (null until `onPlayerEntry`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shop {
    pub shop_rarity_bonus: i32,
    pub merchant: Option<Merchant>,
    /// Not Java: whether the shop screen has opened in this room (`shop_screen::open`), so
    /// the stock has been shown. Before that the stock, rolled at the room's entry, is hidden
    /// and the determinizer re-rolls it (`crate::determinize`); never dumped or compared.
    pub screen_opened: bool,
}

impl Shop {
    /// The field initialisers and the constructor's `merchant = null` (:17-28).
    pub fn new() -> Shop {
        Shop {
            shop_rarity_bonus: 6,
            merchant: None,
            screen_opened: false,
        }
    }
}

impl Default for Shop {
    fn default() -> Self {
        Shop::new()
    }
}

/// `onPlayerEntry()` (:36-43): `playBGM("SHOP")` (audio), the Proceed label (text), then
/// `setMerchant(new Merchant())`.
pub fn on_player_entry(g: &mut Game) {
    let m = merchant::new(g);
    if let Some(s) = g.room.shop.as_mut() {
        s.merchant = m;
    }
}

/// `getCardRarity(roll)` (:45-48): `getCardRarity(roll, false)`, without the relics'
/// `alterCardRarityProbabilities` (the shop's `rollRarity` and the Courier's restock).
pub fn get_card_rarity(g: &mut Game, roll: i32) -> CardRarity {
    abstract_room::get_card_rarity_base(g, roll, false)
}

/// `update()` (:50-57): `super.update()` (COMPLETE: Proceed shown), the merchant's `update()`
/// (its click opens the shop screen), then `updatePurge()` (:59-72), whose body is
/// `ShopScreen.updatePurge`'s ([`shop_screen::update_purge`]): any grid selection left when no
/// screen is up is purged (V9).
pub fn update(g: &mut Game) {
    abstract_room::update(g);
    if g.room.shop.as_ref().is_some_and(|s| s.merchant.is_some()) {
        merchant::update(g);
    }
    shop_screen::update_purge(g);
}
