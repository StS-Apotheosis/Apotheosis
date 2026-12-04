//! Java: com/megacrit/cardcrawl/shop/Merchant.java — the merchant of a shop room
//! (`ShopRoom.merchant`): its constructor rolls the stock's cards (two attacks, two skills, a
//! power: `getCardFromPool(rollRarity(), type, true)` on cardRng, the second of each pair redrawn
//! while it repeats the first's id; then an uncommon and a rare colorless card) and calls
//! `shopScreen.init`, which prices them and rolls the relics and potions; its `update` opens the
//! shop screen on a click. The animation (`AnimatedNpc`), the hitbox's position, the idle
//! messages, the speech timer and bubbles and the voice lines are display (the speech draws on
//! the unseeded cosmetic `MathUtils`).
//!
//! **The colorless slots under a mask** (notes/archive/m3.review.md item 8): with an O9 mask whose
//! colorless pool is empty, Java's `getColorlessCardFromPool` returns null and `.makeCopy()`
//! throws; both engines skip the two slots instead (no draw: `getRandomCard(true, rarity)` on an
//! empty pool draws nothing, and `initCards` prices no colorless card). The oracle's twin is an
//! inserted-line shadow of this constructor (`java/oracle/build.sh`,
//! `Hooks.merchantSkipsColorless`). Since M3 track X ported the colorless cards,
//! `masked:implemented` keeps the pool and the shop stocks both slots as the game does; the skip
//! remains the guard for a mask that turns every colorless card off.

use crate::cards::{Card, CardRef};
use crate::dungeons::abstract_dungeon::{self, CardPool};
use crate::game::Game;
use crate::generated::enums::{CardColor, CardRarity, CardType};
use crate::shop::shop_screen;

/// The merchant's logic state: none in Java beyond the stock it hands to the screen (`cards1`,
/// `cards2`, the screen's lists from `init` on).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merchant {
    /// Not Java: the merchant's click (`hb.hovered && InputHelper.justClickedLeft`), injected at
    /// the room's SHOP decision (`opt 0`) and consumed by the next pass's [`update`] (the room
    /// stage, `ShopRoom.update`).
    pub clicked: bool,
}

/// Whether the merchant skips its two colorless slots: an O9 mask is in force and the colorless
/// pool it leaves is empty (module docs). Not Java: Java would throw there.
pub fn skips_colorless(g: &Game) -> bool {
    g.content_mask.is_some()
        && abstract_dungeon::card_pool(g, CardPool::Colorless)
            .next()
            .is_none()
}

/// `new Merchant()` → `Merchant(0.0F, 0.0F, 1)` (:44-105): the five class cards (each draw a
/// new copy, as `makeCopy` is called on every draw, rejected ones too), the two colorless cards
/// (skipped under a mask that empties their pool, module docs), then `shopScreen.init(cards1,
/// cards2)`. `None` when the episode stopped (`content_missing`). The handles are collected in
/// the game's card scratch, so a room entry allocates nothing here.
pub fn new(g: &mut Game) -> Option<Merchant> {
    // anim = new AnimatedNpc(…): display
    let m = stock(g, &mut |g, c| g.cards.push(c)).map(|()| Merchant { clicked: false });
    // :93-97 idle messages; :99-103 speechTimer, modX/modY, hb.move, shopScreen: display
    m
}

/// Not Java: the determinizer's re-roll of a stock no screen has shown yet
/// (`crate::determinize`; docs/research/2026-10-04-stage3-design.md §2.3 item 5): the
/// constructor's draws and the screen's `init` again on the determinized streams, each new card
/// written over the stale stock's arena card in the same slot (no orphan, no allocation; the
/// stale relics went back to the pool set before the pools were regenerated). The merchant's
/// click flag is kept.
pub fn regenerate_stock(g: &mut Game) {
    let n_colored = g.ui.shop_screen.colored_cards.len();
    let n_colorless = g.ui.shop_screen.colorless_cards.len();
    let mut k = 0;
    let _ = stock(g, &mut |g, c| {
        let s = &g.ui.shop_screen;
        let stale = if k < n_colored {
            Some(s.colored_cards[k].card)
        } else if k - n_colored < n_colorless {
            Some(s.colorless_cards[k - n_colored].card)
        } else {
            None
        };
        k += 1;
        match stale {
            Some(r) => {
                g.cards[r] = c;
                r
            }
            // The stale stock is shorter than the roll (never, with the mask fixed per episode).
            None => g.cards.push(c),
        }
    });
}

/// The constructor's stock (:56-92) and `shopScreen.init` (:103): every accepted card goes
/// through `place`, which puts it in the arena and returns its handle (a push on entry; the
/// determinizer's overwrite). `None` when the episode stopped.
fn stock(g: &mut Game, place: &mut dyn FnMut(&mut Game, Card) -> CardRef) -> Option<()> {
    let mut out = std::mem::take(&mut g.scratch.cards);
    out.clear();
    let r = stock_into(g, place, &mut out);
    out.clear();
    g.scratch.cards = out;
    r
}

fn stock_into(
    g: &mut Game,
    place: &mut dyn FnMut(&mut Game, Card) -> CardRef,
    out: &mut Vec<CardRef>,
) -> Option<()> {
    // :56-62 an attack, redrawn while colorless
    let mut c = shop_screen::roll_card_copy(g, CardType::Attack, true)?;
    while c.def().color == CardColor::Colorless {
        c = shop_screen::roll_card_copy(g, CardType::Attack, true)?;
    }
    out.push(place(g, c));
    // :63-69 a second attack, redrawn while it is the first's id or colorless
    let mut c = shop_screen::roll_card_copy(g, CardType::Attack, true)?;
    while c.id == g.cards[*out.last().expect("an attack")].id
        || c.def().color == CardColor::Colorless
    {
        c = shop_screen::roll_card_copy(g, CardType::Attack, true)?;
    }
    out.push(place(g, c));
    // :70-76 a skill
    let mut c = shop_screen::roll_card_copy(g, CardType::Skill, true)?;
    while c.def().color == CardColor::Colorless {
        c = shop_screen::roll_card_copy(g, CardType::Skill, true)?;
    }
    out.push(place(g, c));
    // :77-83 a second skill
    let mut c = shop_screen::roll_card_copy(g, CardType::Skill, true)?;
    while c.id == g.cards[*out.last().expect("a skill")].id || c.def().color == CardColor::Colorless
    {
        c = shop_screen::roll_card_copy(g, CardType::Skill, true)?;
    }
    out.push(place(g, c));
    // :84-90 a power
    let mut c = shop_screen::roll_card_copy(g, CardType::Power, true)?;
    while c.def().color == CardColor::Colorless {
        c = shop_screen::roll_card_copy(g, CardType::Power, true)?;
    }
    out.push(place(g, c));
    let n1 = out.len();
    // :91-92 an uncommon and a rare colorless card
    if !skips_colorless(g) {
        let c = shop_screen::colorless_card_copy(g, CardRarity::Uncommon)?;
        out.push(place(g, c));
        let c = shop_screen::colorless_card_copy(g, CardRarity::Rare)?;
        out.push(place(g, c));
    }
    shop_screen::init(g, &out[..n1], &out[n1..]);
    if g.error.is_some() {
        return None;
    }
    Some(())
}

/// `update()` (:107-138): the click opens the shop screen while no screen is up and no fade
/// runs (`player.viewingRelics` is UI state, false): the Proceed label, `saidWelcome` and
/// `hb.hovered` are display; `shopScreen.open()`. The speech timer and its lines are display.
pub fn update(g: &mut Game) {
    // hb.update(): hover
    let clicked = g
        .room
        .shop
        .as_mut()
        .and_then(|s| s.merchant.as_mut())
        .is_some_and(|m| std::mem::take(&mut m.clicked));
    if clicked && !g.ui.is_screen_up && !g.is_fading_out {
        // proceedButton.setLabel(NAMES[0]), saidWelcome: display
        shop_screen::open(g);
        // hb.hovered = false: input
    }
    // speechTimer, the idle message (MathUtils), SpeechBubble: display
}
