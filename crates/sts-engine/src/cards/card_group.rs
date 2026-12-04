//! Java: com/megacrit/cardcrawl/cards/CardGroup.java — pile operations on the player's
//! `Vec<CardRef>` piles (index 0 = bottom; the draw pile's top is the last element).

use crate::actions::Action;
use crate::actions::game_action_manager::{self, add_to_turn_start};
use std::cmp::Ordering;

use crate::cards::{Card, CardArena, CardRef, abstract_card, soul_group};
use crate::characters::abstract_player;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::{CardId, PowerId};
use crate::monsters::{abstract_monster, monster_group};
use crate::powers;
use crate::relics;
use crate::rng;
use crate::rng::{JavaUtilRandom, java_shuffle};
use crate::site;
use crate::vfx::{self, Effect};

/// `removeCard(c)` on a non-master pile (:176-185): `group.remove(c)`, first occurrence by
/// identity.
pub fn remove_card(pile: &mut Vec<CardRef>, c: CardRef) {
    if let Some(i) = pile.iter().position(|&x| x == c) {
        pile.remove(i);
    }
}

/// `hand.addToHand(c)` (:201-204).
pub fn add_to_hand(g: &mut Game, c: CardRef) {
    // untip: UI
    g.player.hand.push(c);
}

/// `hand.applyPowers()` (:170-174).
pub fn apply_powers_hand(g: &mut Game) {
    let mut i = 0;
    while i < g.player.hand.len() {
        let cme_len = g.player.hand.len();
        let c = g.player.hand[i];
        abstract_card::apply_powers(g, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.hand.len(), i);
    }
}

/// `hand.refreshHandLayout()` (:206-445). Its logic: the Surrounded monster refresh (Act 4)
/// and the relics' `onRefreshHand` (Unceasing Top), both skipped once all monsters are basically
/// dead; the rest is layout and `glowCheck` (display).
pub fn refresh_hand_layout(g: &mut Game) {
    // Not Java: the call count the screens golden compares (`Ui::refresh_hand_layout_calls`).
    g.ui.refresh_hand_layout_calls = g.ui.refresh_hand_layout_calls.wrapping_add(1);
    if g.mons.list.is_empty() || !monster_group::are_monsters_basically_dead(g) {
        // :208-226 Surrounded (Spire Shield's, Act 4): every monster of the room (dead ones
        // too) recomputes its damage (`applyPowers`, which gives one behind the player its
        // BackAttackPower), and one in front of the player loses its BackAttackPower
        // (`removeSurroundedPower`). An enhanced-for over the group: the bodies only queue.
        // (`monsters != null`: an empty list visits nothing.)
        if has_power(g, Creature::Player, PowerId::Surrounded) {
            let mut i = 0;
            while i < g.mons.list.len() {
                let cme_len = g.mons.list.len();
                let m = g.mons.list[i].r;
                let (flip, px) = (g.player.c.flip_horizontal, g.player.c.draw_x);
                let mx = g.mons.list[i].c.draw_x;
                if flip {
                    if px < mx {
                        abstract_monster::apply_powers(g, m);
                    } else {
                        abstract_monster::apply_powers(g, m);
                        abstract_monster::remove_surrounded_power(g, m);
                    }
                } else if px > mx {
                    abstract_monster::apply_powers(g, m);
                } else {
                    abstract_monster::apply_powers(g, m);
                    abstract_monster::remove_surrounded_power(g, m);
                }
                i += 1;
                crate::cme_guard!(cme_len, g.mons.list.len(), i);
            }
        }
        // :232-238 PURITY achievement: not modelled
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_refresh_hand(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
}

/// `hand.triggerOnOtherCardPlayed(usedCard)` (:1053-1063).
pub fn trigger_on_other_card_played_hand(g: &mut Game, used: CardRef) {
    let mut i = 0;
    while i < g.player.hand.len() {
        let cme_len = g.player.hand.len();
        let c = g.player.hand[i];
        if c != used {
            abstract_card::trigger_on_other_card_played(g, c, used);
        }
        i += 1;
        crate::cme_guard!(cme_len, g.player.hand.len(), i);
    }
    let mut i = 0;
    while i < g.player.c.powers.len() {
        let cme_len = g.player.c.powers.len();
        let p = g.player.c.powers[i];
        powers::on_after_card_played(g, p, used);
        i += 1;
        crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
    }
}

/// Which of the player's piles a `CardGroup` receiver is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pile {
    Draw,
    Hand,
    Discard,
    Exhaust,
    Limbo,
}

pub fn pile_mut(g: &mut Game, p: Pile) -> &mut Vec<CardRef> {
    match p {
        Pile::Draw => &mut g.player.draw,
        Pile::Hand => &mut g.player.hand,
        Pile::Discard => &mut g.player.discard,
        Pile::Exhaust => &mut g.player.exhaust,
        Pile::Limbo => &mut g.player.limbo,
    }
}

pub fn pile(g: &Game, p: Pile) -> &Vec<CardRef> {
    match p {
        Pile::Draw => &g.player.draw,
        Pile::Hand => &g.player.hand,
        Pile::Discard => &g.player.discard,
        Pile::Exhaust => &g.player.exhaust,
        Pile::Limbo => &g.player.limbo,
    }
}

/// `resetCardBeforeMoving(c)` (:954-964) on the receiver pile.
fn reset_card_before_moving(g: &mut Game, from: Pile, c: CardRef) {
    // hoveredCard is always null in the engine.
    game_action_manager::remove_from_queue(g, c);
    // unhover, untip, stopGlowing: UI
    if from == Pile::Draw && g.player.draw.contains(&c) {
        g.know.draw.remove(c); // not Java: crate::know
    }
    remove_card(pile_mut(g, from), c);
}

/// `getTopCard()` (:520-522) of a pile: its last element (the pile is not empty).
pub fn get_top_card(g: &Game, p: Pile) -> CardRef {
    let v = pile(g, p);
    v[v.len() - 1]
}

/// `getNCardFromTop(num)` (:524-526): `group.get(size - 1 - num)` (Seek's draw pile; the index
/// is in range, as Java's `get` would throw otherwise).
pub fn get_n_card_from_top(g: &Game, p: Pile, num: usize) -> CardRef {
    let v = pile(g, p);
    v[v.len() - 1 - num]
}

/// `getBottomCard()` (:528-530): `group.get(0)` (the pile is not empty).
pub fn get_bottom_card(g: &Game, p: Pile) -> CardRef {
    pile(g, p)[0]
}

/// `addToRandomSpot(c)` (:512-518) on a temporary group (a list no pile is: the actions' `tmp`
/// groups of Seek, Skill/Attack from deck to hand, Draw pile to hand): appended when empty, else
/// inserted at `cardRandomRng.random(size - 1)`. The draw pile's own is
/// [`soul_group::add_to_random_spot_draw`], which keeps `g.know` (risks.md R3).
pub fn add_to_random_spot(g: &mut Game, group: &mut Vec<CardRef>, c: CardRef) {
    if group.is_empty() {
        group.push(c);
    } else {
        let n = group.len() as i32;
        let i = rng!(
            g,
            CardRandomRng.random(n - 1),
            site!("CardGroup#addToRandomSpot")
        );
        group.insert(i as usize, c);
    }
}

/// `getRandomCard(rng)` (:553-555) with `AbstractDungeon.cardRandomRng`, the stream every live
/// caller passes (DiscardAction, ExhaustAction, PutOnDeckAction, the random discard-to-hand
/// action): `group.get(rng.random(size - 1))`, no sort (the pile is not empty).
pub fn get_random_card_card_random_rng(g: &mut Game, p: Pile) -> CardRef {
    let n = pile(g, p).len() as i32;
    let k = rng!(
        g,
        CardRandomRng.random(n - 1),
        site!("CardGroup#getRandomCard")
    );
    pile(g, p)[k as usize]
}

/// `sortWithComparator(comp, ascending)` (:1065-1071) on a card group: `group.sort(comp)`, or
/// `group.sort(Collections.reverseOrder(comp))`. `ArrayList.sort` is a stable merge sort (TimSort),
/// and `reverseOrder` reverses the comparator, not the list: equal cards keep their order either
/// way. `sort_by` is stable too, and a stable sort's result is fixed by the comparator, so the
/// orders agree.
fn sort_with_comparator(
    cards: &CardArena,
    group: &mut [CardRef],
    comp: fn(&Card, &Card) -> Ordering,
    ascending: bool,
) {
    if ascending {
        group.sort_by(|&a, &b| comp(&cards[a], &cards[b]));
    } else {
        group.sort_by(|&a, &b| comp(&cards[b], &cards[a]));
    }
}

/// `CardRarityComparator.compare` (:1222-1224): `c1.rarity.compareTo(c2.rarity)`, the enum's
/// declaration order (BASIC, SPECIAL, COMMON, UNCOMMON, RARE, CURSE; `CardRarity`'s values are
/// the ordinals). A card's rarity is static per id (gen-data checks that `upgrade()` keeps it).
fn card_rarity_comparator(c1: &Card, c2: &Card) -> Ordering {
    (c1.def().rarity as u8).cmp(&(c2.def().rarity as u8))
}

/// `StatusCardsLastComparator.compare` (:1240-1246): a STATUS card after any other.
fn status_cards_last_comparator(c1: &Card, c2: &Card) -> Ordering {
    let (s1, s2) = (
        c1.card_type() == CardType::Status,
        c2.card_type() == CardType::Status,
    );
    if s1 && !s2 {
        Ordering::Greater // :1241-1242 `return 1`
    } else if !s1 && s2 {
        Ordering::Less // :1244 `-1`
    } else {
        Ordering::Equal // :1244 `0`
    }
}

/// `sortByRarityPlusStatusCardType(ascending)` (:1077-1080): by rarity (reversed when not
/// `ascending`), then, stably, the STATUS cards last.
pub fn sort_by_rarity_plus_status_card_type(
    cards: &CardArena,
    group: &mut [CardRef],
    ascending: bool,
) {
    sort_with_comparator(cards, group, card_rarity_comparator, ascending); // :1078
    sort_with_comparator(cards, group, status_cards_last_comparator, true); // :1079
}

/// `sortAlphabetically(ascending)` (:1093-1095): by `name` ([`abstract_card::compare_names`],
/// `CardNameComparator`, :1209-1216), reversed when not `ascending`.
pub fn sort_alphabetically(cards: &CardArena, group: &mut [CardRef], ascending: bool) {
    sort_with_comparator(cards, group, abstract_card::compare_names, ascending);
}

/// `moveToHand(c, group)` (:914-926): `group.removeCard(c)` (the draw pile's knowledge follows,
/// `crate::know`), then the hand's `addToTop`, `refreshHandLayout` and `applyPowers`. The card's
/// unhover, lighten, angle, scale and position are display.
pub fn move_to_hand_from(g: &mut Game, group: Pile, c: CardRef) {
    if group == Pile::Draw && g.player.draw.contains(&c) {
        g.know.draw.remove(c); // not Java: crate::know
    }
    remove_card(pile_mut(g, group), c);
    g.player.hand.push(c);
    refresh_hand_layout(g);
    apply_powers_hand(g);
}

/// `moveToHand(c)` (:928-940) on the receiver pile: `resetCardBeforeMoving(c)` (the queue entry,
/// the pile and its knowledge), then the hand's `addToTop`, `refreshHandLayout` and
/// `applyPowers`. UseCardAction's `returnToHand` and ClarityAction's call it.
pub fn move_to_hand(g: &mut Game, from: Pile, c: CardRef) {
    reset_card_before_moving(g, from, c);
    g.player.hand.push(c);
    refresh_hand_layout(g);
    apply_powers_hand(g);
}

/// `moveToDiscardPile(c)` (:884-890).
pub fn move_to_discard_pile(g: &mut Game, from: Pile, c: CardRef) {
    reset_card_before_moving(g, from, c);
    // shrink, darken: UI
    soul_group::discard(g, c, false);
    abstract_player::on_card_draw_or_discard(g);
}

/// `empower(c)` (:892-896): a played power card leaves the receiver pile (`resetCardBeforeMoving`)
/// and a soul carries it to the player, into no pile ([`soul_group::empower`]).
pub fn empower(g: &mut Game, from: Pile, c: CardRef) {
    reset_card_before_moving(g, from, c);
    // shrink: UI
    soul_group::empower(g, c);
}

/// `moveToDeck(c, randomSpot)` (:942-946): onto the draw pile (its top, or a random spot on
/// `cardRandomRng`) through the soul (R-SOUL).
pub fn move_to_deck(g: &mut Game, from: Pile, c: CardRef, random_spot: bool) {
    reset_card_before_moving(g, from, c);
    // shrink: UI
    soul_group::on_to_deck(g, c, random_spot, false);
}

/// `moveToBottomOfDeck(c)` (:948-952): to the bottom of the draw pile through the soul
/// (R-SOUL; Forethought).
pub fn move_to_bottom_of_deck(g: &mut Game, from: Pile, c: CardRef) {
    reset_card_before_moving(g, from, c);
    // shrink: UI
    soul_group::on_to_bottom_of_deck(g, c);
}

/// `moveToExhaustPile(c)` (:898-912).
pub fn move_to_exhaust_pile(g: &mut Game, from: Pile, c: CardRef) {
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::on_exhaust(g, i, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    let mut i = 0;
    while i < g.player.c.powers.len() {
        let cme_len = g.player.c.powers.len();
        let p = g.player.c.powers[i];
        powers::on_exhaust(g, p, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
    }
    abstract_card::trigger_on_exhaust(g, c);
    reset_card_before_moving(g, from, c);
    vfx::add_to_effect_list(g, Effect::ExhaustCard { c });
    g.player.exhaust.push(c);
    abstract_player::on_card_draw_or_discard(g);
}

/// `initializeDeck(masterDeck)` on the draw pile (:980-1009): `makeSameInstanceOf` copies of
/// the master deck, shuffled on `shuffleRng`, innate and bottled cards on top.
pub fn initialize_deck(g: &mut Game) {
    g.player.draw.clear();
    // new CardGroup(masterDeck, DRAW_PILE): makeSameInstanceOf of each, in order.
    let mut copy: Vec<CardRef> = Vec::with_capacity(g.player.master_deck.len());
    for i in 0..g.player.master_deck.len() {
        let card = abstract_card::make_same_instance_of_in(g, abstract_card::CardAt::Master(i));
        copy.push(g.cards.push(card));
    }
    shuffle(g, &mut copy);
    let mut place_on_top: Vec<CardRef> = Vec::new();
    for &c in &copy {
        let card = &g.cards[c];
        if card.is_innate {
            place_on_top.push(c);
        } else if !card.in_bottle_flame && !card.in_bottle_lightning && !card.in_bottle_tornado {
            // target/current x/y: layout
            g.player.draw.push(c);
        } else {
            place_on_top.push(c);
        }
    }
    for &c in &place_on_top {
        g.player.draw.push(c);
    }
    // Not Java (`crate::know`): a new, shuffled pile. Its innate and bottled cards went on top,
    // and the opening draws take them before the first decision.
    g.know.draw.reset(g.player.draw.len());
    // Java `int` arithmetic (:1004-1005): `masterHandSize` is negative only after a Snecko Eye's
    // or a Ring of the Serpent's wrap past `i32::MAX`, and then the difference wraps too.
    if place_on_top.len() as i32 > g.player.master_hand_size {
        let n = (place_on_top.len() as i32).wrapping_sub(g.player.master_hand_size);
        let a = crate::actions::common::draw_card_action::DrawCardAction::new(
            g,
            Some(crate::creature::Creature::Player),
            n,
            false,
        );
        add_to_turn_start(g, Action::DrawCard(a));
    }
}

/// `shuffle(rng)` with `shuffleRng` (:619-625):
/// `Collections.shuffle(group, new java.util.Random(shuffleRng.randomLong()))`.
pub fn shuffle(g: &mut Game, cards: &mut [CardRef]) {
    let seed = rng!(g, ShuffleRng.random_long(), site!("CardGroup#shuffle"));
    let mut r = JavaUtilRandom::new(seed);
    java_shuffle(cards, &mut r);
}

// ---------------------------------------------------------------------------------------------
// The master deck's groups (`player.masterDeck`, a `MASTER_DECK` CardGroup of card values): the
// filters that build the deck grids' target groups, as indices into `player.master_deck`, and
// the removal with its hooks.

/// `getUpgradableCards()` (J:cards/CardGroup.java:1015-1025): the cards with `canUpgrade()`, in
/// deck order.
pub fn master_deck_upgradable(g: &Game) -> Vec<usize> {
    g.player
        .master_deck
        .iter()
        .enumerate()
        .filter(|(_, c)| abstract_card::can_upgrade(c))
        .map(|(i, _)| i)
        .collect()
}

/// `getPurgeableCards()` (J:cards/CardGroup.java:1037-1047): every card but Necronomicurse,
/// Curse of the Bell and Ascender's Bane, in deck order.
pub fn master_deck_purgeable(g: &Game) -> Vec<usize> {
    g.player
        .master_deck
        .iter()
        .enumerate()
        .filter(|(_, c)| is_purgeable(c))
        .map(|(i, _)| i)
        .collect()
}

/// `getPurgeableCards()`'s test (J:cards/CardGroup.java:1040-1042): not Necronomicurse, Curse of
/// the Bell or Ascender's Bane.
pub fn is_purgeable(c: &Card) -> bool {
    !matches!(
        c.id,
        CardId::Necronomicurse | CardId::CurseOfTheBell | CardId::AscendersBane
    )
}

/// `CardGroup.getGroupWithoutBottledCards(group)` (J:cards/CardGroup.java:1155-1165): the cards
/// of `group` (master-deck indices) not in a bottle, in order (`addToTop` appends).
pub fn without_bottled_cards(g: &Game, group: &[usize]) -> Vec<usize> {
    group
        .iter()
        .copied()
        .filter(|&i| {
            let c = &g.player.master_deck[i];
            !c.in_bottle_flame && !c.in_bottle_lightning && !c.in_bottle_tornado
        })
        .collect()
}

/// `masterDeck.removeCard(c)` (J:cards/CardGroup.java:176-185): the card leaves the deck (:177),
/// then `c.onRemoveFromMasterDeck()` (:179; Parasite's `decreaseMaxHealth(3)`,
/// J:cards/curses/Parasite.java:33-36, the only override) and every relic's
/// `onMasterDeckChange()` (:181-183).
pub fn remove_from_master_deck(g: &mut Game, index: usize) {
    let c = master_deck_detach(g, index);
    abstract_card::on_remove_from_master_deck(g, &c);
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        crate::relics::on_master_deck_change(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}

/// `masterDeck.hasUpgradableCards()` (J:cards/CardGroup.java:1027-1035).
pub fn master_has_upgradable_cards(g: &Game) -> bool {
    g.player.master_deck.iter().any(abstract_card::can_upgrade)
}

// A master-deck card named by its `uid` ([`crate::cards::Card::uid`], Java object identity): the
// consumers that remove more than one card in a poll (Neow's REMOVE_TWO and TRANSFORM_TWO,
// J:neow/NeowReward.java) resolve the grid's indices to uids first, since the deck's values move
// when a card is removed.

/// The master-deck card with `uid`, if it is still in the deck.
pub fn master_card(g: &Game, uid: u32) -> Option<&Card> {
    g.player.master_deck.iter().find(|c| c.uid == uid)
}

/// The master-deck card with `uid`, to write.
pub fn master_card_mut(g: &mut Game, uid: u32) -> Option<&mut Card> {
    g.player.master_deck.iter_mut().find(|c| c.uid == uid)
}

/// The index in the master deck of the card with `uid` (for `abstract_card::upgrade_in`).
pub fn master_card_index(g: &Game, uid: u32) -> Option<usize> {
    g.player.master_deck.iter().position(|c| c.uid == uid)
}

/// `masterDeck.removeCard(c)` (J:cards/CardGroup.java:176-185) for the card with `uid`:
/// `group.remove(c)` (nothing when it is not there: Java's `remove` returns false), then
/// `c.onRemoveFromMasterDeck()` (:179; dispatched on the removed card, so it runs only when the
/// card was there: no caller removes a card twice) and every relic's `onMasterDeckChange()`
/// (:181-183), which run either way.
pub fn master_deck_remove_card(g: &mut Game, uid: u32) {
    remove_card_by_uid(g, uid);
}

/// [`master_deck_remove_card`] returning the removed card as an arena handle: Java's still-live
/// object, which an event keeps in a field (We Meet Again's `cardOption`, Bonfire's
/// `offeredCard`), so the dump gives it an ordinal as Java does. When a relic held the card by
/// reference (a Bottled relic's `card`; We Meet Again's `getRandomNonBasicCard` iterates the raw
/// master deck, bottled cards included, J:events/shrines/WeMeetAgain.java:58-73), the removal
/// already moved it into the arena ([`crate::relics::keep_removed_master_card`]) and the event
/// shares that handle: Java's two fields name one object. `None` if the card is not in the deck.
pub fn master_deck_take_card(g: &mut Game, uid: u32) -> Option<CardRef> {
    let (card, held) = remove_card_by_uid(g, uid)?;
    Some(held.unwrap_or_else(|| g.cards.push(card)))
}

/// `masterDeck.removeCard(c)` for the card with `uid` ([`master_deck_remove_card`]): the removed
/// value, and its arena handle if a relic holds it.
fn remove_card_by_uid(g: &mut Game, uid: u32) -> Option<(Card, Option<CardRef>)> {
    let taken = g
        .player
        .master_deck
        .iter()
        .position(|c| c.uid == uid)
        .map(|i| master_deck_detach_held(g, i));
    // c.onRemoveFromMasterDeck() (:179): Parasite's `decreaseMaxHealth(3)`
    // (J:cards/curses/Parasite.java:33-36); empty in every other card.
    if let Some((c, _)) = &taken {
        abstract_card::on_remove_from_master_deck(g, c);
    }
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        crate::relics::on_master_deck_change(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    taken
}

/// `masterDeck.group.remove(index)`: the card leaves the master deck's list (no hook: the callers
/// run `removeCard`'s, or none for a raw `group.remove`/iterator removal, Pandora's Box and
/// Necronomicon). Every removal goes through here so that a relic holding the card by reference
/// keeps Java's object ([`crate::relics::keep_removed_master_card`]).
pub fn master_deck_detach(g: &mut Game, index: usize) -> Card {
    master_deck_detach_held(g, index).0
}

/// [`master_deck_detach`] with the arena handle a relic that held the card now holds it by
/// (`None`: no relic held it).
fn master_deck_detach_held(g: &mut Game, index: usize) -> (Card, Option<CardRef>) {
    let c = g.player.master_deck.remove(index);
    let held = crate::relics::keep_removed_master_card(g, &c);
    (c, held)
}

/// `masterDeck.addToTop(c)` (J:cards/CardGroup.java:504-506): `group.add(c)`, the end of the
/// list.
pub fn master_deck_add_to_top(g: &mut Game, card: Card) {
    g.player.master_deck.push(card);
}
