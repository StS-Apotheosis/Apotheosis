//! Java: com/megacrit/cardcrawl/events/shrines/GremlinMatchGame.java (`Match and Keep!`) — a
//! memory game over 12 cards: a rare, an uncommon and a common card (`cardRng`), a colorless
//! uncommon (A0-14; `returnColorlessCard`) or a second curse (A15+), a curse (`cardRng`) and the
//! Ironclad's Bash, each with a stat-equivalent copy, shuffled with `new
//! Random(miscRng.randomLong())`. Five attempts; a match obtains `chosenCard.makeCopy()`.
//!
//! **Time (DESIGN §6 item 7, §4.8).** The MATCH_GAME decision (`Decisions.specialEvent`: screen
//! PLAY, `waitTimer == 0`, `!gameDone`) flips face-down card i (`opt i`). The second flip arms
//! `waitTimer`; the match or miss resolves in the next pass with all its RNG already drawn
//! ([`Fields::wait_pending`], the Q gate); the fifth resolution ends the game (`gameDone`, a
//! second gate to CLEAN_UP, a third to COMPLETE and the dialog's return).

use crate::cards::{Card, CardRef, abstract_card};
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::{CardColor, CardRarity};
use crate::generated::ids::{CardId, EventId};
use crate::helpers::card_library;
use crate::relics;
use crate::rng::{JavaUtilRandom, Stream, java_shuffle};
use crate::settle::DecisionKind;
use crate::{rng, site};

/// `GremlinMatchGame` (`Match and Keep!`).
pub struct GremlinMatchGame;

/// The generated id the class registers under (`EventId::MatchAndKeep`).
pub const ID: EventId = EventId::MatchAndKeep;

crate::java_enum! {
    /// `GremlinMatchGame.CUR_SCREEN` (:332-338).
    pub enum CurScreen {
        Intro = "INTRO",
        RuleExplanation = "RULE_EXPLANATION",
        Play = "PLAY",
        Complete = "COMPLETE",
        CleanUp = "CLEAN_UP",
    }
}

crate::java_fields! {
    /// The instance fields (:30-42) in javap order. `hoveredCard` is the card under the oracle's
    /// virtual mouse (`UNDECLARED_ALLOWED`); the second flipped card it names at the resolution
    /// is [`Fields::second`]. `waitTimer` is 0 at every decision (the gate holds while it runs):
    /// [`Fields::wait_pending`] is the gate. `isFlipped` of each board card is
    /// [`Fields::flipped`] (`AbstractCard.isFlipped` is a render field of the card).
    pub struct Fields {
        chosen_card: Option<CardRef> = "chosenCard",
        hovered_card: Option<CardRef> = "hoveredCard" [undeclared],
        card_flipped: bool = "cardFlipped",
        game_done: bool = "gameDone",
        clean_up_called: bool = "cleanUpCalled",
        attempt_count: i32 = "attemptCount",
        cards: Vec<CardRef> = "cards",
        wait_timer: f32 = "waitTimer" [countdown],
        cards_matched: i32 = "cardsMatched",
        screen: CurScreen = "screen",
        matched_cards: Vec<&'static str> = "matchedCards",
        second: Option<CardRef> = "second" [rust_only],
        wait_pending: bool = "wait_pending" [rust_only],
        flipped: Vec<bool> = "flipped" [rust_only],
        /// Not Java: the board cards the player has seen face up (set at the click that flips
        /// one, kept when it turns face down again): the RL env's `event_memory` (DESIGN §6 item
        /// 7, §7.4), beside `cards` like `flipped`.
        revealed: Vec<bool> = "revealed" [rust_only],
    }
}

/// Not Java: what the state reader asks of a board (`crate::canonical::load`, `match_seen`).
impl Fields {
    /// Whether the board is up (the screen PLAY).
    pub fn board_up(&self) -> bool {
        self.screen == CurScreen::Play
    }

    /// Whether this board (a replica's) has turned cards the player of a state has not: fewer
    /// tries left than the state's `tries`, or as many and a card face up that is not the
    /// state's (`up`: its place on the board), or a second one.
    pub fn ahead_of(&self, tries: i64, up: Option<usize>) -> bool {
        let own = self
            .chosen_card
            .and_then(|c| self.cards.iter().position(|&x| x == c));
        let left = self.attempt_count as i64;
        left < tries || left == tries && (self.second.is_some() || own.is_some() && own != up)
    }
}

impl EventClass for GremlinMatchGame {
    /// The colorless card (A0-14) draws through `returnColorlessCard`
    /// ([`abstract_dungeon::return_colorless_card`]).
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    const HIDDEN_PREROLL: bool = true;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::MatchAndKeep(Fields {
            chosen_card: None,
            hovered_card: None,
            card_flipped: false,
            game_done: false,
            clean_up_called: false,
            attempt_count: 5,
            cards: Vec::with_capacity(12),
            wait_timer: 0.0,
            cards_matched: 0,
            screen: CurScreen::Intro,
            matched_cards: Vec::new(),
            second: None,
            wait_pending: false,
            flipped: Vec::with_capacity(12),
            revealed: Vec::with_capacity(12),
        })
    }

    /// `GremlinMatchGame()` (:44-50): `initializeCards()` (:52-89), the shuffle, one button
    /// (OPTIONS 0), `matchedCards`.
    fn construct(g: &mut Game) {
        let Some(mut cards) = initialize_cards(g) else {
            return;
        };
        let seed = rng!(g, MiscRng.random_long(), site!("GremlinMatchGame#<init>"));
        java_shuffle(&mut cards, &mut JavaUtilRandom::new(seed));
        Self::f_mut(g).cards = cards;
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]): the board's port-only flags (every
    /// card face up, none seen yet: nothing flips one before PLAY) beside the loaded `cards`, and
    /// the button. `second` and `wait_pending` load at their INTRO values (none, false). The
    /// rules' page and the last one have one button; the board is [`EventClass::relabel_hidden`]'s
    /// and CLEAN_UP is no decision.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::RuleExplanation => {
                let f = Self::f_mut(g);
                f.flipped = vec![false; f.cards.len()];
                f.revealed = vec![false; f.cards.len()];
                ev_mut(g).dialog.add_option(2, &[], false);
            }
            CurScreen::Complete => ev_mut(g).dialog.add_option(1, &[], false),
            CurScreen::Play | CurScreen::CleanUp => return Err("a page not rebuilt here"),
        }
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::relabel_hidden`]): the board, whose port-only
    /// flags are rebuilt from its declared fields: every card face down but `chosenCard`, and no
    /// card remembered but that one (what the player saw and turned back is the reader's
    /// `match_seen` hint).
    fn relabel_hidden(g: &mut Game) -> Result<bool, &'static str> {
        let f = Self::f_mut(g);
        if f.screen != CurScreen::Play || f.game_done || f.attempt_count <= 0 {
            return Ok(false);
        }
        if f.cards.is_empty()
            || f.cards.len() + 2 * f.matched_cards.len() != 12
            || f.cards_matched != f.matched_cards.len() as i32
            || f.card_flipped != f.chosen_card.is_some()
        {
            return Err("inconsistent match board");
        }
        f.flipped = vec![true; f.cards.len()];
        f.revealed = vec![false; f.cards.len()];
        if f.card_flipped {
            let pos = f
                .cards
                .iter()
                .position(|c| Some(*c) == f.chosen_card)
                .ok_or("flipped card missing from the board")?;
            f.flipped[pos] = false;
            f.revealed[pos] = true;
        }
        Ok(true)
    }

    /// `update()` (:92-120) after `super.update()`: `cards.update()` (display), the PLAY logic
    /// (`updateMatchGameLogic`, :187-254), the CLEAN_UP wait (:98-115), and a second
    /// `buttonEffect` check (a no-op).
    fn update(g: &mut Game) {
        match Self::f(g).screen {
            CurScreen::Play => update_match_game_logic(g),
            CurScreen::CleanUp => {
                // cleanUpCalled, cleanUpCards(): the cards' positions (display).
                Self::f_mut(g).clean_up_called = true;
                if Self::f(g).wait_pending {
                    let f = Self::f_mut(g);
                    f.wait_pending = false;
                    f.screen = CurScreen::Complete;
                    let e = ev_mut(g);
                    e.dialog.show();
                    e.dialog.clear_remaining_options();
                    e.dialog.add_option(1, &[], false);
                }
            }
            _ => {}
        }
    }

    /// `buttonEffect(buttonPressed)` (:257-284).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                if button_pressed == 0 {
                    ev_mut(g).dialog.update_option(0, 2, &[], false);
                    Self::f_mut(g).screen = CurScreen::RuleExplanation;
                }
            }
            CurScreen::RuleExplanation => {
                if button_pressed == 0 {
                    let e = ev_mut(g);
                    e.dialog.remove_option(0);
                    e.dialog.hide();
                    Self::f_mut(g).screen = CurScreen::Play;
                    // placeCards() (:286-293): positions, and every card face down.
                    let f = Self::f_mut(g);
                    for b in f.flipped.iter_mut() {
                        *b = true;
                    }
                }
            }
            CurScreen::Complete => events::open_map(g),
            CurScreen::Play | CurScreen::CleanUp => {}
        }
    }

    /// `Decisions.specialEvent`: on PLAY with no wait pending and the game not done, `opt i` flips
    /// face-down card i.
    fn special_legal(g: &Game, push: &mut dyn FnMut(usize)) -> Option<DecisionKind> {
        let f = Self::f(g);
        if f.screen != CurScreen::Play || f.wait_pending || f.game_done {
            return None;
        }
        for (i, &flipped) in f.flipped.iter().enumerate() {
            if flipped {
                push(i);
            }
        }
        Some(DecisionKind::MatchGame)
    }

    fn gate_pending(g: &Game) -> bool {
        Self::f(g).wait_pending
    }

    /// The determinizer's re-roll of the board ([`redetermine_board`]).
    fn determinize(g: &mut Game) {
        redetermine_board(g);
    }

    /// The card-valued fields in declaration order (canonical_state.md §5.1 step 9b):
    /// `chosenCard` (:30), then the board `cards` (:36); then the port's `second` (Java's
    /// undeclared `hoveredCard`, a board card while it is set).
    fn held_cards(g: &Game, visit: &mut dyn FnMut(CardRef)) {
        let f = Self::f(g);
        if let Some(c) = f.chosen_card {
            visit(c);
        }
        for &c in &f.cards {
            visit(c);
        }
        if let Some(c) = f.second {
            visit(c);
        }
    }
}

/// The constructor's page (:44-50) once the board is dealt: each board card's `isFlipped` false
/// (a new card's) and none revealed ([`Fields::flipped`], [`Fields::revealed`], one per card of
/// `cards`), one button (OPTIONS 0, :48). [`GremlinMatchGame::construct`]'s and
/// [`GremlinMatchGame::relabel`]'s.
fn intro_page(g: &mut Game) {
    let f = GremlinMatchGame::f_mut(g);
    let n = f.cards.len();
    f.flipped = vec![false; n];
    f.revealed = vec![false; n];
    ev_mut(g).dialog.add_option(0, &[], false);
}

/// `initializeCards()` (:52-89): the six base cards (`getCard(rarity).makeCopy()` on `cardRng`,
/// `returnRandomCurse()`, `returnColorlessCard(UNCOMMON).makeCopy()` below A15, the Ironclad's
/// `getStartCardForEvent()`: Bash), each through the relics' `onPreviewObtainCard`, then their
/// stat-equivalent copies appended. `None` when the episode stopped (an empty card pool).
fn initialize_cards(g: &mut Game) -> Option<Vec<CardRef>> {
    let mut ret: Vec<CardRef> = Vec::with_capacity(12);
    for rarity in [CardRarity::Rare, CardRarity::Uncommon, CardRarity::Common] {
        let id = events::get_card_or_stop(g, rarity, Stream::CardRng)?;
        ret.push(events::new_card(g, id));
    }
    if g.ascension_level >= 15 {
        let c = abstract_dungeon::return_random_curse(g);
        ret.push(c);
        let c = abstract_dungeon::return_random_curse(g);
        ret.push(c);
    } else {
        let colorless = abstract_dungeon::return_colorless_card(g, CardRarity::Uncommon);
        // `.makeCopy()` of the returned copy.
        let copy = abstract_card::make_copy_in(g, abstract_card::CardAt::Arena(colorless));
        ret.push(g.cards.push(copy));
        let c = abstract_dungeon::return_random_curse(g);
        ret.push(c);
    }
    // player.getStartCardForEvent() (:69): the class's card, `new Bash()` for the Ironclad
    // (J:characters/Ironclad.java:102-104), Neutralize, Zap and Eruption for the other three
    // (TheSilent.java:97-99, Defect.java:102-104, Watcher.java:132-134); the generated table.
    let start_card = g.player.class.def().start_card_for_event;
    ret.push(events::new_card(g, start_card));
    let mut copies: Vec<CardRef> = Vec::with_capacity(6);
    for &c in &ret {
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_preview_obtain_card(g, i, c);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
        let copy = abstract_card::make_stat_equivalent_copy_in(g, abstract_card::CardAt::Arena(c));
        copies.push(g.cards.push(copy));
    }
    ret.extend(copies);
    // positions: display
    Some(ret)
}

/// A board card's category, the constructor's draw it came from (`initializeCards`, :52-89): a
/// card of the class's colour by its rarity, a colorless card (A0-14), a curse (one category,
/// two at A15+), the class's start card for the event (`Bash`: BASIC; the Ironclad's Bash, the
/// other classes' Neutralize, Zap and Eruption, each the one BASIC card a board can hold).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Rare,
    Uncommon,
    Common,
    Colorless,
    Curse,
    Bash,
}

impl Kind {
    /// The kinds in the constructor's draw order, the two curse categories of A15+ as one kind
    /// drawn twice ([`redetermine_board`]).
    const ORDER: [Kind; 6] = [
        Kind::Rare,
        Kind::Uncommon,
        Kind::Common,
        Kind::Colorless,
        Kind::Curse,
        Kind::Bash,
    ];

    fn of(id: CardId) -> Kind {
        let d = id.def();
        match (d.color, d.rarity) {
            (_, CardRarity::Curse) => Kind::Curse,
            (CardColor::Colorless, _) => Kind::Colorless,
            (_, CardRarity::Basic) => Kind::Bash,
            (_, CardRarity::Rare) => Kind::Rare,
            (_, CardRarity::Uncommon) => Kind::Uncommon,
            _ => Kind::Common,
        }
    }

    /// How many categories of this kind the constructor draws at `ascension`.
    fn categories(self, ascension: i32) -> u32 {
        match self {
            Kind::Colorless => (ascension < 15) as u32,
            Kind::Curse => 1 + (ascension >= 15) as u32,
            _ => 1,
        }
    }
}

/// Not Java: the determinizer's conditional re-roll of the board (`crate::determinize`;
/// docs/research/2026-10-04-stage3-design.md §2.3 item 7, appendix c §2): the cards at the
/// slots the player has never seen face up are replaced by a board the constructor and the
/// public history could have produced, on the determinized streams.
///
/// 1. The board is six categories of two stat-equivalent copies each (`initializeCards`); a
///    revealed card's category is its kind ([`Kind::of`]); a matched pair took its category off
///    the board (`matchedCards`), so the categories still on the board are the constructor's
///    minus those.
/// 2. A category pinned by a revealed on-board card keeps its identity: the hidden slots hold
///    its missing copies (a stat-equivalent copy of the revealed one). With the two curse
///    categories of A15+, each distinct revealed curse id pins one category per full pair seen
///    and one more for an odd copy; the categories left are drawn fresh (possibly the same id).
/// 3. A category nobody has seen is drawn by the constructor's own rule (`getCard(rarity)` on
///    `cardRng`, `returnRandomCurse()`, `returnColorlessCard(UNCOMMON)` on `shuffleRng` with
///    its two copies' ids, Bash), the relics' `onPreviewObtainCard` run on it, then its
///    stat-equivalent copy made: both into hidden slots.
/// 4. The hidden multiset is placed over the hidden slots by the constructor's own shuffle
///    (`Collections.shuffle(…, new Random(miscRng.randomLong()))`, :46), a uniform permutation.
/// 5. Each hidden slot keeps its arena handle, its card overwritten in place: no orphan, no
///    allocation (the handles go through the game's card scratch).
/// 6. Revealed slots, `chosenCard`, `second`, the counters and the dialog are untouched.
fn redetermine_board(g: &mut Game) {
    let ascension = g.ascension_level;
    let (hidden_count, revealed_count) = {
        let f = GremlinMatchGame::f(g);
        let h = f.revealed.iter().filter(|&&r| !r).count();
        (h, f.cards.len() - h)
    };
    if hidden_count == 0 {
        return;
    }
    // The hidden slots' handles, in board order, into the scratch.
    let mut hidden = std::mem::take(&mut g.scratch.cards);
    hidden.clear();
    {
        let f = GremlinMatchGame::f(g);
        hidden.extend(
            f.cards
                .iter()
                .zip(&f.revealed)
                .filter(|(_, r)| !**r)
                .map(|(&c, _)| c),
        );
    }
    // The categories still on the board, per kind.
    let mut remaining = [0u32; 6];
    for k in Kind::ORDER {
        remaining[k as usize] = k.categories(ascension);
    }
    for id in &GremlinMatchGame::f(g).matched_cards {
        if let Some(c) = CardId::ALL.iter().find(|c| c.java_id() == *id) {
            let k = Kind::of(*c) as usize;
            remaining[k] = remaining[k].saturating_sub(1);
        }
    }
    // The revealed on-board cards: (id, handle, copies seen), one row per distinct id, in board
    // order; at most 12 rows.
    let mut seen: [(Option<CardId>, Option<CardRef>, u32); 12] = [(None, None, 0); 12];
    let mut n_seen = 0;
    {
        let f = GremlinMatchGame::f(g);
        for (&c, &r) in f.cards.iter().zip(&f.revealed) {
            if !r {
                continue;
            }
            let id = g.cards[c].id;
            match seen[..n_seen].iter_mut().find(|row| row.0 == Some(id)) {
                Some(row) => row.2 += 1,
                None => {
                    seen[n_seen] = (Some(id), Some(c), 1);
                    n_seen += 1;
                }
            }
        }
    }
    debug_assert!(n_seen <= revealed_count);
    let mut next = 0usize;
    let mut place = |g: &mut Game, hidden: &[CardRef], card: Card| -> Option<CardRef> {
        let r = *hidden.get(next)?;
        g.cards[r] = card;
        next += 1;
        Some(r)
    };
    'kinds: for kind in Kind::ORDER {
        let cats = remaining[kind as usize];
        if cats == 0 {
            continue;
        }
        let mut pinned = 0;
        for row in &seen[..n_seen] {
            let (Some(id), Some(shown), copies) = *row else {
                continue;
            };
            if Kind::of(id) != kind {
                continue;
            }
            pinned += copies.div_ceil(2);
            if copies % 2 == 1 {
                let copy = abstract_card::make_stat_equivalent_copy_in(
                    g,
                    abstract_card::CardAt::Arena(shown),
                );
                if place(g, &hidden, copy).is_none() {
                    break 'kinds;
                }
            }
        }
        debug_assert!(pinned <= cats, "{kind:?}: {pinned} pinned of {cats}");
        for _ in pinned..cats {
            let base = match kind {
                Kind::Rare | Kind::Uncommon | Kind::Common => {
                    let rarity = match kind {
                        Kind::Rare => CardRarity::Rare,
                        Kind::Uncommon => CardRarity::Uncommon,
                        _ => CardRarity::Common,
                    };
                    let Some(id) = events::get_card_or_stop(g, rarity, Stream::CardRng) else {
                        break 'kinds;
                    };
                    card_library::get_card_make_copy_in(g, id)
                }
                Kind::Colorless => {
                    let id = abstract_dungeon::return_colorless_card_id(g, CardRarity::Uncommon);
                    // `returnColorlessCard`'s copy, then `initializeCards`'s `.makeCopy()` of it.
                    let mut first = card_library::get_card_make_copy_in(g, id);
                    abstract_card::make_copy_in(g, abstract_card::CardAt::Value(&mut first))
                }
                Kind::Curse => {
                    let id = card_library::get_curse(g);
                    card_library::get_card_make_copy_in(g, id)
                }
                Kind::Bash => {
                    let id = g.player.class.def().start_card_for_event;
                    card_library::get_card_make_copy_in(g, id)
                }
            };
            let Some(r) = place(g, &hidden, base) else {
                break 'kinds;
            };
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_preview_obtain_card(g, i, r);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
            let copy =
                abstract_card::make_stat_equivalent_copy_in(g, abstract_card::CardAt::Arena(r));
            if place(g, &hidden, copy).is_none() {
                break 'kinds;
            }
        }
    }
    debug_assert_eq!(
        next,
        hidden.len(),
        "Match and Keep: the hidden count does not match the categories"
    );
    // The placement: the hidden handles permuted over the hidden slots.
    let seed = rng!(g, MiscRng.random_long(), site!("GremlinMatchGame#<init>"));
    java_shuffle(&mut hidden, &mut JavaUtilRandom::new(seed));
    {
        let f = GremlinMatchGame::f_mut(g);
        let mut k = 0;
        for (c, &r) in f.cards.iter_mut().zip(&f.revealed) {
            if !r {
                *c = hidden[k];
                k += 1;
            }
        }
    }
    hidden.clear();
    g.scratch.cards = hidden;
}

/// `updateMatchGameLogic()` (:187-254): with no wait pending, the pending click flips its card
/// (the first flip is `chosenCard`; the second arms the wait); with the wait pending, the
/// resolution (a match: both leave the board and `chosenCard.makeCopy()` is obtained through
/// `effectList`; a miss: both face down again), `attemptCount--`, and at 0 `gameDone` with one
/// more wait; the pass after that moves to CLEAN_UP.
fn update_match_game_logic(g: &mut Game) {
    if !GremlinMatchGame::f(g).wait_pending {
        // hoveredCard = null, then the card under the mouse: the clicked one.
        if let Some(i) = ev_mut(g).click.take() {
            let f = GremlinMatchGame::f_mut(g);
            if i < f.cards.len() && f.flipped[i] {
                let card = f.cards[i];
                f.flipped[i] = false;
                f.revealed[i] = true;
                f.hovered_card = Some(card);
                if !f.card_flipped {
                    f.card_flipped = true;
                    f.chosen_card = Some(card);
                } else {
                    f.card_flipped = false;
                    f.second = Some(card);
                    // waitTimer = 1.0F (a match) or 1.25F (a miss): the gate; positions and
                    // draw scales are display.
                    f.wait_pending = true;
                }
            }
        }
    } else {
        let f = GremlinMatchGame::f_mut(g);
        f.wait_pending = false;
        if !f.game_done {
            let (chosen, second) = (f.chosen_card, f.second);
            let (Some(chosen), Some(second)) = (chosen, second) else {
                return;
            };
            let matched = g.cards[chosen].id == g.cards[second].id;
            if matched {
                let chosen_id = g.cards[chosen].id.java_id();
                let f = GremlinMatchGame::f_mut(g);
                f.cards_matched = f.cards_matched.wrapping_add(1);
                remove_card(&mut f.cards, &mut f.flipped, &mut f.revealed, chosen);
                remove_card(&mut f.cards, &mut f.flipped, &mut f.revealed, second);
                f.matched_cards.push(chosen_id);
                let copy = abstract_card::make_copy_in(g, abstract_card::CardAt::Arena(chosen));
                let copy = g.cards.push(copy);
                events::obtain_in_effect_list(g, copy);
                let f = GremlinMatchGame::f_mut(g);
                f.chosen_card = None;
                f.hovered_card = None;
                f.second = None;
            } else {
                let f = GremlinMatchGame::f_mut(g);
                for (k, &c) in f.cards.iter().enumerate() {
                    if c == chosen || c == second {
                        f.flipped[k] = true;
                    }
                }
                f.chosen_card = None;
                f.hovered_card = None;
                f.second = None;
            }
            let f = GremlinMatchGame::f_mut(g);
            f.attempt_count = f.attempt_count.wrapping_sub(1);
            if f.attempt_count == 0 {
                f.game_done = true;
                f.wait_pending = true; // waitTimer = 1.0F
            }
        } else {
            // `else if (gameDone)`: the wait is still running in Java; CLEAN_UP's own wait is
            // the next gate.
            f.screen = CurScreen::CleanUp;
            f.wait_pending = true;
        }
    }
}

/// `cards.group.remove(card)` (by identity) and its `isFlipped` and `revealed` beside it.
fn remove_card(
    cards: &mut Vec<CardRef>,
    flipped: &mut Vec<bool>,
    revealed: &mut Vec<bool>,
    card: CardRef,
) {
    if let Some(k) = cards.iter().position(|&c| c == card) {
        cards.remove(k);
        flipped.remove(k);
        revealed.remove(k);
    }
}
