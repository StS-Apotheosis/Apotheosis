//! The reopen convention (DESIGN §6 "Environment conventions"; notes/archive/m3.review.md item 24b, A5):
//! the env's memory of the agent's skips in the current room, which takes three useless reopens
//! out of the mask, and the env's other no-op masks: the deck grid's two useless cancels, a shop
//! potion under Sozu and an empty shop purge. Nothing can change between the skip and the reopen that the agent could not
//! have done before the skip, so each reopen is a wasted step, and at γ = 1 a free loop:
//!
//! - **The boss chest after a boss relic `skip`:** the skip closes the chest with the same three
//!   relics (`BossChest.close`, J:rewards/chests/BossChest.java:61-64), and its `opt 0` at
//!   CHEST would offer them again. Masked: the decision keeps Proceed (`confirm`), which the
//!   single-legal rule then applies.
//! - **A skipped card reward:** the card screen's `skip` leaves its item on the reward screen
//!   (J:screens/CardRewardScreen.java:310-319 removes it only on a pick), whose `opt i` would open
//!   the same cards. Masked: that item's `opt i` at COMBAT_REWARD (the other items stay) **while
//!   the screen holds as many unclaimed RELIC items as at the skip**. A relic claimed after the
//!   skip can change what the card item gives (Singing Bowl's +2 Max HP button on the reopened
//!   screen, J:screens/CardRewardScreen.java:517-519; the eggs upgrade every card of the screen's
//!   reward items when equipped and the card on obtain, J:relics/MoltenEgg2.java:21-29, 37, and
//!   Toxic, Frozen alike; Ceramic Fish pays 9 gold per card obtained,
//!   J:relics/CeramicFish.java:31-32), so a claim offers the item again; nothing else on the
//!   screen can (a potion, the gold, another card item). A later skip of the same item is
//!   remembered with the screen's new relic count.
//! - **The merchant after leaving the shop screen:** the screen's `skip` returns to the room's
//!   SHOP decision, whose `opt 0` would re-enter the same shop. Masked: the room keeps Proceed.
//!
//! **The deck grid's cancels** (the user, 2026-10-05: every loop that changes nothing is squashed
//! in the env) are masked by the same rule without memory, from the grid's own state
//! ([`noop_cancel`]): each returns to a state the agent had just left, so a line through it is the
//! same line without it.
//! - **The confirm step's cancel** (`cancelUpgrade`, J:screens/select/GridCardSelectScreen.java:
//!   679-714, from J:ui/buttons/CancelButton.java:104): a deck grid's pick of one card to
//!   upgrade, transform or purge opens a confirm step (:171-222), whose cancel returns to the
//!   same grid. Masked: the pick is the decision, and its
//!   lone Confirm is applied by the single-legal rule. (A curse's transform preview redraws on
//!   `cardRng` once per pass of the step, :287-293, so a cancel there also moves a hidden counter
//!   the agent cannot see; not a choice the policy should have.)
//! - **A cancellable deck grid's cancel** (the campfire's Smith and Toke,
//!   J:vfx/campfire/CampfireSmithEffect.java:57, CampfireTokeEffect.java:51; the shop's purge,
//!   J:shop/ShopScreen.java:1015-1025): closes the grid back to the campfire's choice
//!   (`campfireUI.reopen()`, J:ui/buttons/CancelButton.java:92-101) or the shop screen, with
//!   nothing spent (no relic overrides `onSmith`, J:relics/AbstractRelic.java:595; the purge is
//!   paid once its pick is confirmed). Masked: choosing Smith, Toke or the purge commits to a
//!   pick.
//!
//! **The shop screen's no-op clicks** ([`noop_rows`]): the engine, as the oracle, lists an
//! affordable potion slot while Sozu is held, whose click only flashes the relic
//! (J:shop/StorePotion.java:71-73), and the purge while some master-deck card is purgeable, though
//! the purge grid leaves out the bottled cards (J:shop/ShopScreen.java:1015-1025), so with every
//! purgeable card in a bottle the grid is empty and only its cancel leads out. Both masked.
//!
//! **An unsupported path** ([`unsupported_rows`]; the M3 exit's F4, the user's decision of
//! 2026-10-05; docs/DEVIATIONS.md): the purge on the shop screen while the shop's reward screen
//! (Orrery's or Cauldron's, bought in this shop) still holds items ([`purge_unsupported`]). Its
//! grid's confirm would close back to COMBAT_REWARD (`closeCurrentScreen`'s GRID case,
//! J:dungeons/AbstractDungeon.java:2512-2516), where no consumer of the pick runs, and the map
//! could then take the player out with it held: Java carries the pick, unpaid, to the next shop's
//! `ShopRoom.updatePurge`, which the engine does not model (it stops UNIMPLEMENTED there,
//! `sts_engine::settle::track_grid_pick`). Masked: the purge is offered again once every item is
//! claimed. Not a no-op: the agent loses the purge in that state (rare: a shop's Orrery or
//! Cauldron with items left, then a purge). Lockstep's random-play generators withhold the same
//! input ([`unsupported_input`], sts-oracle's `StsEngine::departs`).
//!
//! **The engine's legal lists stay the jar's:** only the env's mask leaves the reopens and cancels
//! out (`StsGame::legal_mask`), so lockstep, which compares the engine's lists rendered through
//! [`super::mask::mask_legal_strings`], is unchanged, and a driver of the real game (the oracle's,
//! a CommunicationMod bridge) applies the same masks to the screens the game shows. Nothing is
//! masked when it would leave the decision no action outside the potion verbs (none is known:
//! Proceed, or on a labelled reward screen its cancel or the map button, is legal beside each
//! reopen, and a grid's picks or its Confirm beside its cancel; the guard keeps the env from
//! stranding the agent if such a state ever exists).
//!
//! **Memory:** per room, keyed by `(act_num, floor_num)` (every room transition moves the floor,
//! J:dungeons/AbstractDungeon.java:1855), so leaving the room forgets it; a skipped card reward
//! is remembered by its item's first card (`CardRef`s are never reused within an episode, so the
//! handle is the item's identity) with the screen's RELIC item count at the skip. Fixed size,
//! `Copy`: no allocation. The deck grid's cancels need no memory.

use super::mask::{self, Rows};
use crate::layout::{Action, OPTION_ROWS};
use crate::schema::DecisionKind;
use sts_engine::Game;
use sts_engine::cards::{CardRef, card_group};
use sts_engine::characters::abstract_player::has_relic;
use sts_engine::generated::enums::CurrentScreen;
use sts_engine::generated::ids::RelicId;
use sts_engine::input::Input;
use sts_engine::rewards::reward_item::RewardType;
use sts_engine::rooms::RoomClass;
use sts_engine::shop::shop_screen::{self, ShopClick};

/// The skipped card rewards one room remembers: a reward screen holds a few card items at most
/// (the room's, Prayer Wheel's second); a skip past the capacity is not remembered, so its reopen
/// stays offered (never a wrong mask).
pub const MAX_SKIPPED_CARD_REWARDS: usize = 8;

/// No room: the memory of a fresh episode.
const NO_ROOM: (i32, i32) = (i32::MIN, i32::MIN);

/// Whether `g`'s shop screen is up (the SHOP decision's screen form; else its room form).
pub fn shop_screen_up(g: &Game) -> bool {
    g.ui.is_screen_up && g.ui.screen == CurrentScreen::Shop
}

/// The room key of `g` (module docs).
fn room_of(g: &Game) -> (i32, i32) {
    (g.act_num, g.floor_num)
}

/// The skips of one room (module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reopens {
    /// The room the skips were made in.
    room: (i32, i32),
    /// The boss relic screen was skipped.
    boss_relics: bool,
    /// The shop screen was left.
    shop: bool,
    /// The skipped card rewards' items, by their first card, each with the screen's RELIC item
    /// count at its last skip; `len` of them.
    cards: [(CardRef, u8); MAX_SKIPPED_CARD_REWARDS],
    len: usize,
}

impl Default for Reopens {
    fn default() -> Self {
        Reopens::NONE
    }
}

impl Reopens {
    /// Nothing skipped.
    pub const NONE: Reopens = Reopens {
        room: NO_ROOM,
        boss_relics: false,
        shop: false,
        cards: [(CardRef(u32::MAX), 0); MAX_SKIPPED_CARD_REWARDS],
        len: 0,
    };

    /// Records that the input applied at decision `kind` of `g` (before it is applied) is a
    /// `skip`: the boss relic screen's, the card reward screen's (with the reward screen's item it
    /// was opened from and the screen's RELIC item count: module docs), or the shop screen's
    /// leave. Other skips (a grid's or a labelled reward screen's cancel, a card reward with no
    /// item behind it) leave nothing to reopen.
    pub fn note_skip(&mut self, g: &Game, kind: DecisionKind) {
        let room = room_of(g);
        if self.room != room {
            *self = Reopens {
                room,
                ..Reopens::NONE
            };
        }
        match kind {
            DecisionKind::BossRelic => self.boss_relics = true,
            DecisionKind::Shop if shop_screen_up(g) => self.shop = true,
            DecisionKind::CardReward => {
                let rewards = &g.ui.combat_reward.rewards;
                let relics = relic_items(g);
                let item =
                    g.ui.card_reward
                        .r_item
                        .and_then(|i| rewards.get(i))
                        .filter(|it| it.ty == RewardType::Card);
                let Some(&c) = item.and_then(|it| it.cards.first()) else {
                    return;
                };
                if let Some(e) = self.cards[..self.len].iter_mut().find(|e| e.0 == c) {
                    e.1 = relics;
                } else if self.len < MAX_SKIPPED_CARD_REWARDS {
                    self.cards[self.len] = (c, relics);
                    self.len += 1;
                }
            }
            _ => {}
        }
    }

    /// The golden test's bridge only (its recovery, `StsGame::hints`): this memory as a value for
    /// a game loaded from a state of the same room (`g`: the replica that made the skips, still
    /// in that room). A skipped card reward is named by its item's place on `g`'s reward screen
    /// and its cards (`[id, upgrades]` each), so that [`Self::from_hint`] finds the same item on
    /// the loaded game's screen or drops it; one whose item `g`'s screen no longer holds is left
    /// out (nothing to reopen).
    pub fn hint(&self, g: &Game) -> sts_engine::canonical::Value {
        use sts_engine::canonical::Value;
        let mine = self.room == room_of(g);
        let mut cards = Vec::new();
        if mine {
            for &(c, relics) in &self.cards[..self.len] {
                let Some((i, it)) =
                    g.ui.combat_reward
                        .rewards
                        .iter()
                        .enumerate()
                        .find(|(_, it)| it.ty == RewardType::Card && it.cards.first() == Some(&c))
                else {
                    continue;
                };
                cards.push(Value::obj([
                    ("cards", card_sigs(g, &it.cards)),
                    ("item", Value::Int(i as i64)),
                    ("relics", Value::Int(relics as i64)),
                ]));
            }
        }
        Value::obj([
            ("boss_relics", Value::Bool(mine && self.boss_relics)),
            ("cards", Value::Arr(cards)),
            ("shop", Value::Bool(mine && self.shop)),
        ])
    }

    /// The memory [`Self::hint`] wrote, for the loaded game `g`; and whether a skipped card
    /// reward was dropped (no item of `g`'s reward screen holds those cards, or several do and
    /// none at the skip's place: the memory then knows less, never something else).
    pub fn from_hint(g: &Game, v: &sts_engine::canonical::Value) -> (Reopens, bool) {
        let flag = |k: &str| v.get(k).and_then(|b| b.as_bool()) == Some(true);
        let mut out = Reopens {
            room: room_of(g),
            boss_relics: flag("boss_relics"),
            shop: flag("shop"),
            ..Reopens::NONE
        };
        let mut dropped = false;
        for e in v.get("cards").and_then(|l| l.as_array()).unwrap_or(&[]) {
            // The item of those cards: the one at the skip's place if it is, else the only one
            // (items before it may have been claimed since).
            let rewards = &g.ui.combat_reward.rewards;
            let is = |it: &&sts_engine::rewards::reward_item::RewardItem| {
                it.ty == RewardType::Card && e.get("cards") == Some(&card_sigs(g, &it.cards))
            };
            let at = e
                .get("item")
                .and_then(|i| i.as_i64())
                .and_then(|i| rewards.get(usize::try_from(i).ok()?))
                .filter(is);
            let mut alike = rewards.iter().filter(is);
            let item = at.or_else(|| match (alike.next(), alike.next()) {
                (Some(it), None) => Some(it),
                _ => None,
            });
            let relics = e
                .get("relics")
                .and_then(|r| r.as_i64())
                .and_then(|r| u8::try_from(r).ok());
            match (item.and_then(|it| it.cards.first()), relics) {
                (Some(&c), Some(relics)) if out.len < MAX_SKIPPED_CARD_REWARDS => {
                    out.cards[out.len] = (c, relics);
                    out.len += 1;
                }
                _ => dropped = true,
            }
        }
        (out, dropped)
    }

    /// Forgets the skips once `g` is in another room.
    pub fn forget_if_left(&mut self, g: &Game) {
        if self.room != NO_ROOM && self.room != room_of(g) {
            *self = Reopens::NONE;
        }
    }

    /// Whether the boss relic screen was skipped in `g`'s room (its chest's reopen is masked).
    pub fn boss_relics_skipped(&self, g: &Game) -> bool {
        self.room == room_of(g) && self.boss_relics
    }

    /// The option rows (bit `r` = CHOOSE_OPTION row `r`, the decision's `opt r`) whose reopen
    /// the convention masks at decision `kind` of `g`: the boss chest's `opt 0` at CHEST, the
    /// merchant's `opt 0` in the shop room, a remembered skipped card reward item's `opt i` at
    /// COMBAT_REWARD while the screen's RELIC item count is the skip's. Whether each is legal is
    /// the caller's business.
    pub fn rows(&self, g: &Game, kind: DecisionKind) -> u32 {
        if self.room != room_of(g) {
            return 0;
        }
        match kind {
            DecisionKind::Chest if self.boss_relics => 1,
            DecisionKind::Shop if self.shop && !shop_screen_up(g) => 1,
            DecisionKind::CombatReward if self.len > 0 => {
                let relics = relic_items(g);
                let mut rows = 0u32;
                for (i, it) in g.ui.combat_reward.rewards.iter().enumerate() {
                    if i < OPTION_ROWS
                        && it.ty == RewardType::Card
                        && it
                            .cards
                            .first()
                            .is_some_and(|c| self.cards[..self.len].contains(&(*c, relics)))
                    {
                        rows |= 1 << i;
                    }
                }
                rows
            }
            _ => 0,
        }
    }
}

/// A reward item's cards as `[id, upgrades]` each ([`Reopens::hint`]).
fn card_sigs(g: &Game, cards: &[CardRef]) -> sts_engine::canonical::Value {
    use sts_engine::canonical::Value;
    Value::Arr(
        cards
            .iter()
            .map(|&c| {
                let c = &g.cards[c];
                Value::Arr(vec![
                    Value::str(c.id.java_id()),
                    Value::Int(c.times_upgraded as i64),
                ])
            })
            .collect(),
    )
}

/// The RELIC items on `g`'s reward screen (module docs: a claim may change a card item).
fn relic_items(g: &Game) -> u8 {
    g.ui.combat_reward
        .rewards
        .iter()
        .filter(|it| it.ty == RewardType::Relic)
        .count()
        .min(u8::MAX as usize) as u8
}

/// Whether the cancel (`skip`) of `g`'s decision `kind` is one of the deck grid's useless cancels
/// (module docs): the confirm step's, or the campfire's or the shop's cancellable deck grid's.
/// Whether it is legal is the caller's business.
pub fn noop_cancel(g: &Game, kind: DecisionKind) -> bool {
    if kind != DecisionKind::DeckSelect {
        return false;
    }
    let s = &g.ui.grid;
    if s.confirm_screen_up {
        return true;
    }
    let cancellable = (s.for_upgrade || s.for_transform || s.for_purge) && s.can_cancel;
    // Only the campfire's Smith and Toke and the shop's purge open such a grid today; a new one
    // must be checked to cancel back to the state it was opened from before it is masked.
    debug_assert!(
        !cancellable
            || g.room.class == RoomClass::RestRoom
            || g.ui.previous_screen == Some(CurrentScreen::Shop),
        "a cancellable deck grid outside the campfire and the shop: check its cancel is a no-op"
    );
    cancellable
}

/// The option rows of `g`'s decision `kind` (its rows `rows`) whose choice changes nothing
/// (module docs): on the shop screen, the potion slots the engine lists while Sozu is held, and
/// the purge when every purgeable master-deck card is bottled. Whether each is legal is the
/// caller's business.
pub fn noop_rows(g: &Game, rows: &Rows, kind: DecisionKind) -> u32 {
    if kind != DecisionKind::Shop || !shop_screen_up(g) {
        return 0;
    }
    let sozu = has_relic(g, RelicId::Sozu);
    let empty_purge = !g.player.master_deck.iter().any(|c| {
        card_group::is_purgeable(c)
            && !c.in_bottle_flame
            && !c.in_bottle_lightning
            && !c.in_bottle_tornado
    });
    if !sozu && !empty_purge {
        return 0;
    }
    let mut out = 0u32;
    shop_screen::legal(g, |i, click| {
        let noop = match click {
            ShopClick::Potion(_) => sozu,
            ShopClick::Purge => empty_purge,
            _ => false,
        };
        if noop
            && let Some(Action::ChooseOption { row }) = mask::action_of_rows(rows, Input::Opt(i))
        {
            out |= 1 << row;
        }
    });
    out
}

/// Whether the purge on `g`'s shop screen is the unsupported path (module docs): the shop screen
/// is up and the reward screen still holds items, so the purge grid's confirm would close back
/// to COMBAT_REWARD (`closeCurrentScreen`'s GRID case tests exactly `combatRewardScreen.rewards`
/// non-empty, J:dungeons/AbstractDungeon.java:2514; nothing changes the list while the grid is
/// up, and `nextRoomTransition` clears it on entering the shop, :1794, so only an Orrery or
/// Cauldron bought here fills it).
pub fn purge_unsupported(g: &Game) -> bool {
    shop_screen_up(g) && !g.ui.combat_reward.rewards.is_empty()
}

/// The shop screen's `opt i` of the purge, if the engine lists it (`shop_screen::legal`).
fn purge_option(g: &Game) -> Option<usize> {
    let mut out = None;
    shop_screen::legal(g, |i, click| {
        if click == ShopClick::Purge {
            out = Some(i);
        }
    });
    out
}

/// Whether `input` at `g`'s decision is the purge on the unsupported path ([`purge_unsupported`]):
/// the input lockstep's random-play generators withhold (sts-oracle's `StsEngine::departs`).
pub fn unsupported_input(g: &Game, input: Input) -> bool {
    match input {
        Input::Opt(i) => purge_unsupported(g) && purge_option(g) == Some(i),
        _ => false,
    }
}

/// The option rows of `g`'s decision `kind` (its rows `rows`) that lead to an unsupported path
/// (module docs): on the shop screen, the purge while [`purge_unsupported`]. Whether each is
/// legal is the caller's business.
pub fn unsupported_rows(g: &Game, rows: &Rows, kind: DecisionKind) -> u32 {
    if kind != DecisionKind::Shop || !purge_unsupported(g) {
        return 0;
    }
    match purge_option(g).and_then(|i| mask::action_of_rows(rows, Input::Opt(i))) {
        Some(Action::ChooseOption { row }) => 1 << row,
        _ => 0,
    }
}
