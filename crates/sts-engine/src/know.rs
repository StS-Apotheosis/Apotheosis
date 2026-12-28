//! Java: (none) — **not Java state**: what the player has publicly seen of the draw pile's order
//! (DESIGN §7.4's public-knowledge tracker, `g.know.draw`), for the RL env's observation (the
//! card rows' `pos`/`pos_known`). Game logic never reads it; it is never dumped or compared.
//!
//! A draw-pile card's position is public when the player saw it placed at a known spot: on top
//! (`addToTop`, `moveToDeck(c, false)`: Headbutt's DiscardPileToTopOfDeckAction, Warcry's
//! PutOnDeckAction, Pride's copy through MakeTempCardInDrawPileAction) or at the bottom
//! (`addToBottom`). Every pile operation then moves what is known the way the operation moves
//! the cards, using only what the player sees:
//!
//! - a push on top (known or not: EmptyDeckShuffleAction's cards arrive one at a time on top of
//!   the pile, in the shuffled discard pile's hidden order) moves every known card one down;
//! - a draw (or Havoc's PlayTopCardAction) takes the top card, known or not, and moves every
//!   known card one up;
//! - `addToRandomSpot` (`random(size - 1)`, J:cards/CardGroup.java:512-518) never places a card on
//!   top, so only the top card keeps its known position;
//! - a known card taken out of the pile moves the known cards below it one up; an unknown card
//!   taken out (its position is hidden) leaves only the top card known;
//! - a rebuilt pile (`initializeDeck`'s shuffle, the room's clear) forgets everything
//!   ([`DrawKnow::reset`]; a future ShuffleAction of the draw pile too);
//! - a scry (`ScryAction`'s grid, J:actions/utility/ScryAction.java:44-55) shows the top cards
//!   of the pile in pile order, the top card first, so each shown card's position becomes
//!   known ([`DrawKnow::reveal_top`]) when the grid opens; nothing below them is learned, and a
//!   known card below them stays known. The cards the player then discards leave through the
//!   hooked `moveToDiscardPile`, each a known card taken out, so the kept ones move up and stay
//!   known, in their order, on top of the pile.
//!
//! Knowledge is only ever dropped, never invented, so dropping is always safe; the tracker keeps
//! at most [`DRAW_KNOW_CAP`] cards and forgets the deepest one past that. It also keeps the
//! pile's length, moved by every hooked operation, so [`DrawKnow::check`] (run at every decision
//! in debug builds, `settle::run_until_decision`) catches an operation that bypassed it, even one
//! below every known card. **Every draw-pile mutation calls the tracker** (docs/PORTING.md).
//!
//! **A hidden potion roll** ([`HiddenPotionRoll`], `g.know.potion_roll`): Colosseum's first fight
//! sets `rewardAllowed = false` (J:events/city/Colosseum.java:45, the game's only writer of
//! `false`), yet the end-battle block's `addPotionToRewards` still rolls and moves
//! `blizzardPotionMod` by ±10 (J:rooms/AbstractRoom.java:343-351, 669-700) while its item is
//! never shown (the reopen clears the rewards). The env's history scalar shows the mod minus that
//! roll's delta, the last value the player could know (the user's convention, 2026-10-06), and the
//! determinizer re-samples the roll from its recorded chance. The record ends where
//! `dungeonTransitionSetup` zeroes the mod.
//!
//! **Hidden card rarities** ([`HiddenCardRoll`], `g.know.card_roll`): three openers of the
//! reward screen take the card reward its `setupItemReward` just drew off the screen before the
//! player can see it: Neow's THREE_SMALL_POTIONS (J:neow/NeowReward.java:278-297), Cauldron's
//! `onEquip` (J:relics/Cauldron.java:20-39, bought in a shop) and Calling Bell's `update`
//! (J:relics/CallingBell.java:38-56: `open()` then `rewards.clear()`, at the boss chest, whose
//! `TreasureRoomBoss` is no `TreasureRoom`, or in Neow's room after a boss swap). The draw's
//! `getRewardCards` still rolled a rarity per card and moved `cardBlizzRandomizer` (−1 per
//! COMMON down to −40, back to 5 on a RARE; J:dungeons/AbstractDungeon.java:1529-1596). (Every
//! other opener keeps its card reward on the screen or draws none: `noCardsInRewards`, a
//! chest's or a rest site's room.) The
//! same convention as the potion roll (the user, 2026-12-10; reported by GitHub user Yu-feng-Li,
//! StS-Apotheosis/Apotheosis issue #11): the env's history scalar shows the **public** counter,
//! the value the player could know (the counter before the first hidden draw, moved since by
//! every shown COMMON), and the determinizer rolls the hidden rarities again in each world from
//! the record (the counter before them, the cards rolled, the room's rarity bands at the draw)
//! and replays the shown COMMONs after them. The record holds public facts alone (the hidden
//! part is the true counter itself). It ends when the counter is public again: any RARE reset
//! (`getRewardCards`' and `getColorlessRewardCards`'); an act's start does not reset the counter
//! and keeps it. At most [`HIDDEN_CARD_DRAWS`] hidden draws stack: each source comes once a run,
//! Neow's potions and a Neow swap to Calling Bell exclude each other, and a boss chest's Bell
//! follows the boss's card reward, whose RAREs end any record; so at most one of Neow's or the
//! Bell's, then Cauldron's.
//!
//! **A waiting autoplay's hidden target** ([`HiddenTarget`]; not a field of [`Know`]: each waiting
//! play carries its own). Distilled Chaos, Mayhem and Havoc roll the target of the card they play
//! when they queue the play (`PlayTopCardAction(getRandomMonster(null, true, cardRandomRng), …)`:
//! J:potions/DistilledChaosPotion.java:40, powers/MayhemPower.java:42, cards/red/Havoc.java:31),
//! and the play can wait behind a select. The game never shows such a target before the card
//! acts: `PlayTopCardAction` shows the card with `applyPowers()`, no target (:51), whatever else
//! walks the card queue looks at the item's card alone (J:cards/CardGroup.java:435, 537, 834,
//! characters/AbstractPlayer.java:1068, 1488), and a reticle is drawn for the monster the player's
//! own cursor is on (AbstractPlayer.java:2188-2212, ui/panels/PotionPopUp.java:411). What the
//! player does know is the monsters the roll was over: that is the record, carried from the
//! action (`PlayTopCardAction::rolled`) through `NewQueueCardAction::rolled` to the queue item
//! (`CardQueueItem::rolled`), and the determinizer draws the target again from it. A target that
//! is public has none ([`HiddenTarget::NONE`]): a card the player aimed, and the copy a power or
//! relic queues (Double Tap, Burst, Amplify, Duplication, Echo Form, Necronomicon), which waits
//! behind the original and takes the target the original acts on. No Java field and no part of the
//! canonical state: `FIELDS`, `f` and the queue item's dump do not name it.

use crate::Game;
use crate::cards::CardRef;
use crate::monsters::{MonRef, monster_group};

/// Most draw-pile cards whose position the tracker holds at once.
pub const DRAW_KNOW_CAP: usize = 16;

/// The public knowledge of one game (module docs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Know {
    pub draw: DrawKnow,
    /// The act's hidden potion roll, if any (module docs).
    pub potion_roll: Option<HiddenPotionRoll>,
    /// The card rarities rolled unseen since the counter was last public, if any (module docs).
    pub card_roll: Option<HiddenCardRoll>,
}

/// A potion roll whose result the player never saw (module docs): the ±10 it moved
/// `blizzardPotionMod` by (−10: a potion dropped) and the roll's chance in percent (`40 +
/// blizzardPotionMod` before it; 100 under White Beast Statue, where the result is certain).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenPotionRoll {
    pub delta: i32,
    pub chance: i32,
}

/// Most hidden card draws one [`HiddenCardRoll`] holds: Neow's or Calling Bell's, then
/// Cauldron's (module docs).
pub const HIDDEN_CARD_DRAWS: usize = 2;

/// The card rarities rolled where the player never saw them (module docs), since
/// `cardBlizzRandomizer` was last public: all of it public facts, so that the determinizer can
/// roll them again and the env can show the public counter. `cardBlizzRandomizer` itself (the
/// true value) is the hidden part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenCardRoll {
    /// `cardBlizzRandomizer` before the first hidden draw (public then).
    pub start: i32,
    /// The hidden draws, oldest first: `draws[..len]`.
    pub draws: [HiddenCardDraw; HIDDEN_CARD_DRAWS],
    pub len: u8,
}

/// One hidden card draw of a [`HiddenCardRoll`]: `n` rarities `rollRarity` rolled
/// (`cardRng.random(99)` plus the counter) against the room's bands at the draw
/// (`abstract_room::card_rarity_bands`: below `rare` a RARE, at or past `rare + uncommon` a
/// COMMON, else UNCOMMON), and the COMMONs the player was shown after it (before the next one).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HiddenCardDraw {
    pub n: u8,
    pub rare: i32,
    pub uncommon: i32,
    pub shown: u32,
}

/// The most monsters a [`HiddenTarget`] holds. The game's groups have at most five living ones
/// (Reptomancer with four daggers, the five small slimes).
pub const HIDDEN_TARGET_POOL: usize = 8;

/// The random target of a waiting autoplay, rolled and not shown (module docs): the monsters the
/// game rolled it over, in the group's order then. All of it public; the target itself (the
/// action's base `target`, the queue item's `monster`) is the hidden part, uniform over them
/// (`cardRandomRng.random(0, n - 1)`, J:monsters/MonsterGroup.java:176), and nothing the player
/// sees while the play waits depends on it. **A monster that died since the roll stays in:** the
/// target may be it, and a card that aims is then not played (`canUse`, J:cards/AbstractCard.java:870).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenTarget {
    pool: [MonRef; HIDDEN_TARGET_POOL],
    len: u8,
}

impl HiddenTarget {
    /// No hidden target: public, or none at all.
    pub const NONE: HiddenTarget = HiddenTarget {
        pool: [MonRef(0); HIDDEN_TARGET_POOL],
        len: 0,
    };

    /// The record of a `getRandomMonster(null, true, …)` made now: the monsters it picks from
    /// ([`monster_group::is_random_target`]). None of them, no roll: [`Self::NONE`]. A group too
    /// large for the record (none in the game) has none either: its target stays as rolled.
    pub fn of_roll_now(g: &Game) -> HiddenTarget {
        let mut t = HiddenTarget::NONE;
        if monster_group::are_monsters_basically_dead(g) {
            return t;
        }
        for m in g
            .mons
            .list
            .iter()
            .filter(|m| monster_group::is_random_target(m))
        {
            if t.len as usize == HIDDEN_TARGET_POOL {
                return HiddenTarget::NONE;
            }
            t.pool[t.len as usize] = m.r;
            t.len += 1;
        }
        t
    }

    /// The monsters the target was rolled over (empty for a public target).
    pub fn pool(&self) -> &[MonRef] {
        &self.pool[..self.len as usize]
    }
}

/// `cardBlizzRandomizer` after `k` COMMONs from `c` (J:dungeons/AbstractDungeon.java:1545-1551:
/// `-= cardBlizzGrowth`, then `<= cardBlizzMaxOffset` sets it to the floor), `k` times.
pub fn after_commons(c: i32, k: u32) -> i32 {
    use crate::dungeons::abstract_dungeon::{CARD_BLIZZ_GROWTH, CARD_BLIZZ_MAX_OFFSET};
    if k == 0 {
        return c;
    }
    let c = c.saturating_sub((k as i32).saturating_mul(CARD_BLIZZ_GROWTH));
    c.max(CARD_BLIZZ_MAX_OFFSET)
}

impl HiddenCardRoll {
    /// The draws, oldest first.
    pub fn draws(&self) -> &[HiddenCardDraw] {
        &self.draws[..self.len as usize]
    }

    /// The counter the player can know: [`HiddenCardRoll::start`] moved by every shown COMMON
    /// since (the hidden draws left out).
    pub fn public(&self) -> i32 {
        let shown = self
            .draws()
            .iter()
            .fold(0u32, |a, d| a.saturating_add(d.shown));
        after_commons(self.start, shown)
    }

    /// The counter after every hidden draw rolled as `rarities` says (one call per rarity, the
    /// draw and the counter before the roll given; it returns the rarity) and every shown COMMON
    /// replayed: the determinizer's re-roll ([`crate::determinize`]) and the tests'.
    pub fn replay(
        &self,
        mut rarity: impl FnMut(&HiddenCardDraw, i32) -> crate::generated::enums::CardRarity,
    ) -> i32 {
        use crate::dungeons::abstract_dungeon::CARD_BLIZZ_START_OFFSET;
        use crate::generated::enums::CardRarity;
        let mut c = self.start;
        for d in self.draws() {
            for _ in 0..d.n {
                match rarity(d, c) {
                    CardRarity::Common => c = after_commons(c, 1),
                    CardRarity::Rare => c = CARD_BLIZZ_START_OFFSET,
                    _ => {}
                }
            }
            c = after_commons(c, d.shown);
        }
        c
    }

    /// Whether some outcome of the hidden draws leaves the counter at `c`: every rarity a roll
    /// (`cardRng.random(99)`, 0 to 99, plus the counter) can reach in its draw's bands, the shown
    /// COMMONs replayed. Public facts alone: the state reader's test of a replica's record
    /// against a state's counter (`canonical::load::hints`).
    pub fn can_leave(&self, c: i32) -> bool {
        use crate::dungeons::abstract_dungeon::CARD_BLIZZ_START_OFFSET;
        let mut now = vec![self.start];
        for d in self.draws() {
            for _ in 0..d.n {
                let mut next = Vec::with_capacity(now.len() * 3);
                for &x in &now {
                    let (lo, hi) = (x as i64, x as i64 + 99);
                    let (rare, common) = (d.rare as i64, d.rare as i64 + d.uncommon as i64);
                    if lo < rare {
                        next.push(CARD_BLIZZ_START_OFFSET);
                    }
                    if hi >= common {
                        next.push(after_commons(x, 1));
                    }
                    if lo.max(rare) < (hi + 1).min(common) {
                        next.push(x);
                    }
                }
                next.sort_unstable();
                next.dedup();
                now = next;
            }
            for x in &mut now {
                *x = after_commons(*x, d.shown);
            }
        }
        now.contains(&c)
    }
}

/// What [`begin_hidden_card_draw`] saw before a reward screen's setup that draws a card reward
/// the caller then takes off the screen unseen.
#[derive(Clone, Copy, Debug)]
pub struct HiddenCardStart {
    prior: Option<HiddenCardRoll>,
    before: i32,
    rare: i32,
    uncommon: i32,
}

/// Not Java (module docs): called before the reward screen's setup whose card reward the caller
/// removes unseen (Neow's THREE_SMALL_POTIONS, Cauldron's `onEquip`, Calling Bell's `update`).
/// Takes the record out while the hidden draw runs (its COMMONs are not shown and its RARE does
/// not make the counter public) and notes the counter and the room's rarity bands;
/// [`end_hidden_card_draw`] puts it back with the draw added. A record already there (Neow's or
/// the Bell's, at Cauldron's purchase) means the counter the draw reads carries a hidden part: a
/// read of the world (`crate::world`). The setup draws one card reward in these rooms (Prayer
/// Wheel's second is a monster room's alone, where no opener runs in a game: Cauldron is bought
/// in a shop, the Bell is had at the boss chest or Neow; the Bell clears every card item, whose
/// cards its caller sums).
pub fn begin_hidden_card_draw(g: &mut crate::Game) -> HiddenCardStart {
    let prior = g.know.card_roll.take();
    if prior.is_some() {
        crate::world::mark(g, crate::world::WorldRead::CardRoll); // not Java: crate::world
    }
    let (rare, uncommon) = crate::rooms::abstract_room::card_rarity_bands(g);
    HiddenCardStart {
        prior,
        before: g.rng.card_blizz_randomizer,
        rare,
        uncommon,
    }
}

/// Not Java (module docs): the card reward of `n` cards the setup drew is off the screen unseen
/// (`n` 0: there was none, nothing was rolled): the record of [`begin_hidden_card_draw`] back,
/// with this draw added.
pub fn end_hidden_card_draw(g: &mut crate::Game, s: HiddenCardStart, n: usize) {
    if n == 0 {
        g.know.card_roll = s.prior;
        return;
    }
    let mut r = s.prior.unwrap_or(HiddenCardRoll {
        start: s.before,
        draws: [HiddenCardDraw::default(); HIDDEN_CARD_DRAWS],
        len: 0,
    });
    let d = HiddenCardDraw {
        n: n.min(u8::MAX as usize) as u8,
        rare: s.rare,
        uncommon: s.uncommon,
        shown: 0,
    };
    // Neow's or the Bell's, then Cauldron's (module docs): a third cannot come.
    debug_assert!(
        (r.len as usize) < HIDDEN_CARD_DRAWS,
        "a third hidden card draw"
    );
    if (r.len as usize) < HIDDEN_CARD_DRAWS {
        r.draws[r.len as usize] = d;
        r.len += 1;
    }
    g.know.card_roll = Some(r);
}

/// Not Java (module docs): a COMMON the player is shown moved `cardBlizzRandomizer`
/// (`getRewardCards`): the public counter moves with it.
pub fn shown_common(g: &mut crate::Game) {
    if let Some(r) = g.know.card_roll.as_mut()
        && let Some(d) = r.draws[..r.len as usize].last_mut()
    {
        d.shown = d.shown.saturating_add(1);
    }
}

/// The draw-pile cards whose position is public, by offset from the top (0 = the next card
/// drawn), ascending, and the pile's length as the hooked operations moved it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawKnow {
    n: u8,
    at: [(CardRef, u32); DRAW_KNOW_CAP],
    len: u32,
}

impl Default for DrawKnow {
    fn default() -> Self {
        DrawKnow {
            n: 0,
            at: [(CardRef::default(), 0); DRAW_KNOW_CAP],
            len: 0,
        }
    }
}

impl DrawKnow {
    /// The known cards and their offsets from the top, top first.
    pub fn entries(&self) -> &[(CardRef, u32)] {
        &self.at[..self.n as usize]
    }

    /// Whether card `c` is a known draw-pile card.
    pub fn is_known(&self, c: CardRef) -> bool {
        self.entries().iter().any(|&(k, _)| k == c)
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// The pile's length as the hooked operations moved it.
    pub fn pile_len(&self) -> usize {
        self.len as usize
    }

    /// A pile of `len` cards of which `known` are at their offsets from the top (ascending, as
    /// [`DrawKnow::entries`] gives them; past [`DRAW_KNOW_CAP`] the deepest are dropped): the
    /// state reader's carry-over of a replica's knowledge (`canonical::load::load_with`'s hints).
    pub fn known(len: usize, known: &[(CardRef, u32)]) -> DrawKnow {
        let mut k = DrawKnow {
            len: len as u32,
            ..DrawKnow::default()
        };
        for &e in known.iter().take(DRAW_KNOW_CAP) {
            k.at[k.n as usize] = e;
            k.n += 1;
        }
        k
    }

    /// Forgets every position: the pile was rebuilt or shuffled and now holds `len` cards.
    pub fn reset(&mut self, len: usize) {
        self.n = 0;
        self.len = len as u32;
    }

    /// A card pushed on top: `Some` if the player saw which card went there, `None` if not.
    pub fn push_top(&mut self, c: Option<CardRef>) {
        self.len += 1;
        for e in &mut self.at[..self.n as usize] {
            e.1 += 1;
        }
        let Some(c) = c else {
            return;
        };
        if self.n as usize == DRAW_KNOW_CAP {
            self.n -= 1; // forget the deepest
        }
        self.at.copy_within(0..self.n as usize, 1);
        self.at[0] = (c, 0);
        self.n += 1;
    }

    /// The top card left the pile (a draw, PlayTopCardAction).
    pub fn pop_top(&mut self) {
        self.len -= 1;
        let n = self.n as usize;
        if n > 0 && self.at[0].1 == 0 {
            self.at.copy_within(1..n, 0);
            self.n -= 1;
        }
        for e in &mut self.at[..self.n as usize] {
            e.1 -= 1;
        }
    }

    /// The player was shown the top `shown.len()` cards of the pile, `shown[0]` the top card
    /// (a scry's grid): each is now known at its offset. The pile does not change. What was
    /// known below the shown cards stays; what was known among them is the same fact again.
    /// Past [`DRAW_KNOW_CAP`] cards the deepest are forgotten (the deepest of the shown ones
    /// first if more than the cap were shown at once).
    pub fn reveal_top(&mut self, shown: &[CardRef]) {
        debug_assert!(
            shown.len() <= self.len as usize,
            "more cards shown than the pile holds"
        );
        let k = shown.len().min(DRAW_KNOW_CAP);
        // The entries below the shown cards, kept in order after them.
        let n = self.n as usize;
        let first_below = self.at[..n]
            .iter()
            .position(|&(_, pos)| pos as usize >= shown.len())
            .unwrap_or(n);
        let below = (n - first_below).min(DRAW_KNOW_CAP - k);
        self.at.copy_within(first_below..first_below + below, k);
        for (i, &c) in shown[..k].iter().enumerate() {
            self.at[i] = (c, i as u32);
        }
        self.n = (k + below) as u8;
    }

    /// Card `c` was put at the bottom.
    pub fn insert_bottom(&mut self, c: CardRef) {
        self.len += 1;
        if (self.n as usize) < DRAW_KNOW_CAP {
            self.at[self.n as usize] = (c, self.len - 1);
            self.n += 1;
        }
    }

    /// A card went to a random spot below the top (`addToRandomSpot` on a non-empty pile).
    pub fn insert_random(&mut self) {
        self.len += 1;
        self.keep_top_only();
    }

    /// Card `c` was taken out of the pile (from wherever it was).
    pub fn remove(&mut self, c: CardRef) {
        self.len -= 1;
        let n = self.n as usize;
        match self.at[..n].iter().position(|&(k, _)| k == c) {
            Some(i) => {
                self.at.copy_within(i + 1..n, i);
                self.n -= 1;
                for e in &mut self.at[i..self.n as usize] {
                    e.1 -= 1;
                }
            }
            None => self.keep_top_only(),
        }
    }

    fn keep_top_only(&mut self) {
        if self.n > 0 && self.at[0].1 == 0 {
            self.n = 1;
        } else {
            self.n = 0;
        }
    }

    /// Whether the pile has the tracked length and every known card is where the tracker says,
    /// in `draw` (index 0 = bottom).
    pub fn check(&self, draw: &[CardRef]) -> Result<(), String> {
        let len = draw.len();
        if self.len as usize != len {
            return Err(format!(
                "the draw pile has {len} cards, the tracker {}: a draw-pile operation bypassed \
                 sts_engine::know (known {:?})",
                self.len,
                self.entries()
            ));
        }
        let mut last = None;
        for &(c, pos) in self.entries() {
            let pos = pos as usize;
            if last.is_some_and(|l| pos <= l) {
                return Err(format!("offsets out of order: {:?}", self.entries()));
            }
            last = Some(pos);
            if pos >= len || draw[len - 1 - pos] != c {
                return Err(format!(
                    "card {c:?} is not at offset {pos} from the top of the draw pile \
                     ({len} cards; known {:?})",
                    self.entries()
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A draw pile (index 0 = bottom) and its tracker, moved together.
    struct Pile {
        cards: Vec<CardRef>,
        k: DrawKnow,
    }

    impl Pile {
        fn new(n: u32) -> Pile {
            let mut k = DrawKnow::default();
            k.reset(n as usize);
            Pile {
                cards: (0..n).map(CardRef).collect(),
                k,
            }
        }
        fn top(&mut self, c: u32, seen: bool) {
            self.cards.push(CardRef(c));
            self.k.push_top(seen.then_some(CardRef(c)));
        }
        fn draw(&mut self) -> CardRef {
            self.k.pop_top();
            self.cards.pop().unwrap()
        }
        fn random(&mut self, c: u32, at: usize) {
            assert!(at < self.cards.len());
            self.cards.insert(at, CardRef(c));
            self.k.insert_random();
        }
        fn bottom(&mut self, c: u32) {
            self.cards.insert(0, CardRef(c));
            self.k.insert_bottom(CardRef(c));
        }
        fn take(&mut self, c: u32) {
            let i = self.cards.iter().position(|&x| x == CardRef(c)).unwrap();
            self.cards.remove(i);
            self.k.remove(CardRef(c));
        }
        fn known(&self) -> Vec<(u32, u32)> {
            self.k.check(&self.cards).unwrap();
            self.k.entries().iter().map(|&(c, p)| (c.0, p)).collect()
        }
    }

    #[test]
    fn tops_draws_and_bottoms() {
        let mut p = Pile::new(5);
        assert!(p.known().is_empty());
        p.top(10, true); // Warcry
        p.top(11, false); // an unseen arrival on top
        p.top(12, true); // Headbutt
        assert_eq!(p.known(), [(12, 0), (10, 2)]);
        p.bottom(13);
        assert_eq!(p.known(), [(12, 0), (10, 2), (13, 8)]);
        assert_eq!(p.draw(), CardRef(12));
        assert_eq!(p.known(), [(10, 1), (13, 7)]);
        assert_eq!(p.draw(), CardRef(11));
        assert_eq!(p.known(), [(10, 0), (13, 6)]);
        // A known card taken out from the middle moves the ones below it up.
        p.top(14, true);
        p.take(10);
        assert_eq!(p.known(), [(14, 0), (13, 6)]);
    }

    #[test]
    fn a_random_spot_or_an_unknown_removal_keeps_only_the_top() {
        // addToRandomSpot inserts at `random(size - 1)`: every index but the top's.
        for at in 0..6 {
            let mut p = Pile::new(4);
            p.top(10, true);
            p.top(11, true);
            p.random(20, at);
            assert_eq!(p.known(), [(11, 0)], "insert at {at}");
        }
        let mut p = Pile::new(4);
        p.top(10, true);
        p.top(11, false);
        p.random(20, 2);
        assert!(p.known().is_empty(), "the top was not known");
        let mut p = Pile::new(4);
        p.top(10, true);
        p.top(11, true);
        p.take(2);
        assert_eq!(p.known(), [(11, 0)]);
        // Drawing a known card while an unknown one is on top cannot happen: the top goes first.
        let mut p = Pile::new(2);
        p.top(10, true);
        p.top(11, false);
        p.draw();
        assert_eq!(p.known(), [(10, 0)]);
    }

    #[test]
    fn the_cap_forgets_the_deepest() {
        let mut p = Pile::new(0);
        for c in 0..DRAW_KNOW_CAP as u32 + 3 {
            p.top(c, true);
        }
        let k = p.known();
        assert_eq!(k.len(), DRAW_KNOW_CAP);
        assert_eq!(k[0], (DRAW_KNOW_CAP as u32 + 2, 0));
        assert_eq!(k[DRAW_KNOW_CAP - 1].1, DRAW_KNOW_CAP as u32 - 1);
        p.bottom(99);
        assert_eq!(
            p.known().len(),
            DRAW_KNOW_CAP,
            "full: the bottom card is not added"
        );
        let mut p = Pile::new(3);
        p.top(10, true);
        p.k.reset(p.cards.len());
        assert!(p.known().is_empty());
    }

    /// A scry of the top cards: the shown ones become known in pile order, a known card below
    /// them stays, and each discard of a shown card moves the kept ones up.
    #[test]
    fn a_scry_reveals_the_top_and_the_kept_cards_keep_their_places() {
        // The pile, bottom first: 0 1 2 3 4 (4 on top).
        let reveal = |p: &mut Pile, n: usize| {
            let shown: Vec<CardRef> = p.cards.iter().rev().take(n).copied().collect();
            p.k.reveal_top(&shown);
        };
        // Nothing discarded: the three shown cards are known where they are.
        let mut p = Pile::new(5);
        reveal(&mut p, 3);
        assert_eq!(p.known(), [(4, 0), (3, 1), (2, 2)]);
        // One discarded (the middle one): the card below it moves up.
        p.take(3);
        assert_eq!(p.known(), [(4, 0), (2, 1)]);
        // All three discarded: nothing of the scry is left, and the new top is unknown.
        let mut p = Pile::new(5);
        reveal(&mut p, 3);
        for c in [4, 2, 3] {
            p.take(c);
        }
        assert!(p.known().is_empty());
        assert_eq!(p.k.pile_len(), 2);
        // A pile smaller than the amount shows the whole pile; an empty pile shows nothing.
        let mut p = Pile::new(2);
        reveal(&mut p, 2);
        assert_eq!(p.known(), [(1, 0), (0, 1)]);
        let mut p = Pile::new(0);
        reveal(&mut p, 0);
        assert!(p.known().is_empty());
        // Knowledge from before the scry: a known card below the shown ones stays known, one
        // among them is the same fact, and a draw after the scry takes the known top.
        let mut p = Pile::new(3);
        p.bottom(10);
        p.top(11, true);
        p.top(12, false);
        assert_eq!(p.known(), [(11, 1), (10, 5)]);
        reveal(&mut p, 2);
        assert_eq!(p.known(), [(12, 0), (11, 1), (10, 5)]);
        assert_eq!(p.draw(), CardRef(12));
        assert_eq!(p.known(), [(11, 0), (10, 4)]);
        // A second scry over a longer prefix replaces the entries it covers.
        reveal(&mut p, 3);
        assert_eq!(p.known(), [(11, 0), (2, 1), (1, 2), (10, 4)]);
    }

    /// A scry never invents knowledge past the cap: the shown cards come first and the deepest
    /// entries are dropped.
    #[test]
    fn a_scry_at_the_cap_forgets_the_deepest() {
        let mut p = Pile::new(0);
        for c in 0..DRAW_KNOW_CAP as u32 {
            p.top(c, true);
        }
        for c in 100..103 {
            p.top(c, false);
        }
        // 16 known at offsets 3..19, three unknown on top; the scry shows the top four.
        let shown: Vec<CardRef> = p.cards.iter().rev().take(4).copied().collect();
        p.k.reveal_top(&shown);
        let k = p.known();
        assert_eq!(k.len(), DRAW_KNOW_CAP);
        assert_eq!(&k[..4], [(102, 0), (101, 1), (100, 2), (15, 3)]);
        assert_eq!(k[DRAW_KNOW_CAP - 1], (3, 15));
        // More cards shown than the cap holds: the top 16 of them.
        let mut p = Pile::new(DRAW_KNOW_CAP as u32 + 4);
        let shown: Vec<CardRef> = p.cards.iter().rev().copied().collect();
        p.k.reveal_top(&shown);
        let k = p.known();
        assert_eq!(k.len(), DRAW_KNOW_CAP);
        assert_eq!((k[0], k[DRAW_KNOW_CAP - 1]), ((19, 0), (4, 15)));
    }

    #[test]
    fn check_finds_a_bypassed_operation() {
        let mut p = Pile::new(3);
        p.top(10, true);
        p.cards.push(CardRef(11)); // pushed without the tracker
        assert!(p.k.check(&p.cards).is_err());
        // An insert below every known card moves no known card, but the length tells.
        let mut p = Pile::new(3);
        p.top(10, true);
        p.cards.insert(0, CardRef(12));
        assert!(p.k.check(&p.cards).unwrap_err().contains("bypassed"));
        // And with nothing known at all.
        let mut p = Pile::new(3);
        p.cards.remove(1);
        assert!(p.k.check(&p.cards).is_err());
    }
}
