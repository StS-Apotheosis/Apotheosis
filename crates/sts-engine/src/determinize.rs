//! Java: (none) — determinization for search (DESIGN §14's hook; notes/design.md "Learning
//! approach"; docs/research/2026-10-04-stage3-design.md §2): a game whose hidden state is
//! resampled from a seed, with everything public left as it is, so that a search over clones of
//! it never reads the true draw order, the true RNG state or the true future of the run.
//!
//! **What is hidden** (the design's §1): in combat the order of the draw pile's cards at
//! positions the public tracker does not know ([`crate::know`]; under Frozen Eye the whole order
//! is public and nothing is permuted); under Runic Dome the current move of every monster whose
//! move the player cannot tell ("Under Runic Dome" below); at every decision the state of every
//! RNG stream and
//! [`Game::seed`], the random target of an autoplay that still waits ("A waiting autoplay's target"
//! below), the unconsumed tails of the encounter lists, the order of the act's
//! `bossList` past its public bosses (A20 Act 3's second boss until its room), the relic pools'
//! order and the keys `canSpawn` rejected unseen, a closed chest's pre-roll, a shop's stock
//! before its screen showed it, the events' pre-rolled private fields (Dead Adventurer's search
//! order, the Wheel's result at the spin button, Match and Keep's unrevealed board, The Joust's
//! `ownerWins` on its JOUST screen, and each later event's own,
//! [`crate::events::EventClass::determinize`]), Colosseum's hidden potion roll (the ±10 its
//! first fight moved `blizzardPotionMod` by, `g.know.potion_roll`), and the card rarities rolled
//! unseen by Neow's THREE_SMALL_POTIONS, Cauldron's purchase and Calling Bell
//! (`cardBlizzRandomizer` while `g.know.card_roll` holds them). **What is kept** because the
//! player's history determines it, though the observation forgets it (D2): the pools' contents,
//! the event lists, the `?` chances, the two pity counters (less a hidden roll's part), the purge
//! cost, the map, the boss, every open screen's items, the current fight (a list's head while
//! its room lasts). The orb slots and their orbs, the stance and the action manager's channel,
//! stance and mantra counters (the other characters' state) are public too, on the screen or
//! the player's own history, and are left as they are. The colorless pool's shuffled order
//! (`returnColorlessCard`, kept by Java) goes back to the built order: its shuffles' seeds are
//! hidden.
//!
//! **The streams: `loadSeeds` with a fresh seed (D1).** A determinization seed `D` gives a run
//! seed `S_D` ([`run_seed`]); every run-level stream becomes `new Random(S_D, counter)`
//! (J:dungeons/AbstractDungeon.java:395-415, what a save reload builds), the per-floor streams
//! `new Random(S_D + floorNum, counter)` (:1864-1868), the courier stream the same from
//! `S_D + floor`, `mapRng` the act's `new Random(S_D + actNum)`, `+ actNum * 100`, `+ actNum *
//! 200` or `+ actNum * 300` (Exordium's, TheCity's, TheBeyond's, TheEnding's) at counter 0,
//! `NeowEvent.rng` `new Random(S_D, counter)` when it exists (J:neow/NeowEvent.java:379),
//! `Settings.seed` `S_D`. So the
//! determinized state is "the real game with seed `S_D` after the same number of public calls":
//! the two places where the game reconstructs a stream from `(seed, counter)` (the `?` roll's
//! duplicate that then becomes `eventRng`, the event pick's duplicate, :1884-1896,
//! J:rooms/EventRoom.java:17-22) stay exact. `mapRng` is drawn after the act's map only by the
//! burning elite's buff (under the final act: `mapRng.random(0, 3)` in its fight's
//! `preBattlePrep`, J:rooms/MonsterRoomElite.java:28-56), a roll hidden until that fight: the
//! fresh stream draws it again in every determinized world (inside the fight the buff is public,
//! as powers or max HP, and nothing reads `mapRng` again).
//!
//! **The regeneration: the constructor's own code, conditioned on the public facts** (§2.3),
//! run on the streams at `new Random(S_D)` in the constructors' order before the streams are
//! set to their counters, so that with an empty history the result *is* `Game::new_run(S_D)`
//! (the fresh-run identity test), or in Acts 2-4 the run of `S_D` built to that act: the
//! earlier acts' constructors' `monsterRng` draws (their lists and boss shuffle, discarded); in
//! Act 4 (TheEnding, behind the final act) its fixed lists and boss list, which its constructor
//! builds without a draw, less what the rooms popped; in Acts 1-3 the
//! act's encounter lists' hidden tails by its own `populateMonsterList` and
//! `populateFirstStrongEnemy` over its own pools and `generateExclusions` (TheCity's,
//! TheBeyond's: two weak entries, then the strong ones) from the first hidden position with the
//! seen entries as the rules' predecessors ([`crate::game::ListRecord`]); the act's
//! `initializeBoss` shuffle with the public facts put back ([`crate::game::BossRecord`]: a boss
//! start's head, the bosses whose rooms removed them); the five relic pools by
//! `initializeRelicList`'s shuffles over the full generated pools, then every key outside the
//! pools' contents, the rejects and an unseen shop stock removed; a closed chest's
//! `randomizeReward`; an unseen shop stock by `new Merchant()`; the events' fields by their
//! classes' generators ([`crate::events::EventClass::determinize`]); the hidden potion roll by
//! `addPotionToRewards`' own draw, `potionRng.random(0, 99)` against its recorded chance; the
//! hidden card rarities by `rollRarity`'s own draw, `cardRng.random(99)` plus the counter against
//! the bands recorded at the hidden draw (the room's then, not the current one), from the
//! counter recorded before it, the shown COMMONs after it replayed (before an unseen shop's
//! stock, whose rarity rolls read the counter). Both hidden rolls are drawn from their prior,
//! not conditioned on what the player has seen since (later reward rarities, later potion
//! drops, which the true values bias).
//!
//! **Under Runic Dome: the monsters' current moves** (stage 2 of the Runic Dome chapter,
//! docs/research/2026-12-11-runic-dome-intent-tokens-handoff.md; notes/design.md "A world under
//! Runic Dome"). The intents are not drawn there, so a monster's current move is hidden; what the
//! player knows is the belief `P(now)` that [`crate::move_dist`] records at every set
//! ([`crate::monsters::MonsterGroup::beliefs`]). For every monster whose belief has more than one
//! outcome and whose move has not been executed ([`samples_move`]), a world holds one outcome
//! drawn with its probability from a generator of this module's own (`MOVE_SALT`, the seed and
//! the monster's spawn ordinal: never a game stream), and the monster is made that outcome:
//! [`crate::move_dist::as_if`] writes `move_`, the history's last entry and the AI fields the
//! script left, and `createIntent` (the engine's own) recomputes the intent's copies
//! (`nextMove`, `intent`, `intentBaseDmg`, and for an attack `intentDmg` and the multi fields).
//! For a move with no damage number `createIntent` leaves the three display fields stale
//! (`intentDmg`, `intentMultiAmt`, `isMultiDmg`), and what is stale there can be a hidden
//! move's: the true one a sample replaced, or one a trigger's certain set replaced (a slime's
//! SPLIT over a move nobody saw). So every monster whose current move is public or sampled and
//! has no damage number gets the constructor's values there. **The belief is kept**: it
//! is public knowledge, the same in every world, and the game goes on recording from it (the
//! turn's dispatcher makes the sampled move public when it executes; a reroll before the turn
//! mixes over the belief, whatever move the world holds). A certain belief and a move on screen
//! need nothing, and a game without Runic Dome holds no belief: one flag test.
//!
//! *The monsters draw independently.* At a roll each monster draws from `aiRng` on public inputs
//! (its own AI fields and executed history, HP, the group's public state), so given the public
//! history the hidden moves of two monsters are independent and the product of the beliefs is
//! their joint distribution. It rests on no script reading another monster's hidden move: none
//! does (`getMove` and the turns' own sets read their own monster and public facts of the
//! group: who lives, for Gremlin Leader's gremlins, Reptomancer's daggers and the Centurion's
//! ally, and the allies' missing HP for the Healer).
//! The one cross read in the game is `GainBlockRandomMonsterAction` (the Shield Gremlin's turn
//! reads whether each other gremlin's intent is ESCAPE): a turn's action, not a script, on moves
//! that are certain in every belief (a gremlin's ESCAPE is set by a trigger the player sees),
//! and marked as a read all the same (`crate::world`). A class whose script did read another's
//! hidden move would need the joint distribution recorded: [`dome_refusal`] is where it would
//! be refused until then.
//!
//! *What is refused* ([`dome_refusal`]; the env's `determinize` asks it, this module's
//! [`determinize`] samples what it can and leaves the rest as rolled): in a fight under Runic
//! Dome, a live monster with a move and no recorded belief ([`crate::move_dist::NowSource::
//! Unrecorded`]: a state loaded in the middle of a fight records from its next set on, as does a
//! Dome handed over mid-fight), a live monster of a class not yet audited
//! ([`crate::monsters::move_dist_audited`]: its belief is the defaults', right or not), a belief
//! that is not exact (the probe hit a bound; two paths to one move left different AI fields),
//! and a monster whose intent's copies are no outcome's (a set with no `createIntent` since:
//! what the copies hold is then an older intent, which the belief does not describe; no state
//! at a decision has it today, [`intent_is_an_outcomes`]).
//!
//! **A base damage rolled at construction that the player has not seen** (with or without
//! Runic Dome; docs/research/2026-12-11-runic-dome/hidden-information.md, H3 x C5). A Louse
//! rolls its bite and a Darkling its Nip in the constructor, `monsterHpRng.random(lo, hi)`
//! ([`crate::monsters::MonsterClass::rolled_damage`]; uniform on the range, and nothing the
//! player sees before the attack's number depends on it), and the amount shows only through
//! that attack's intent or hit ([`crate::monsters::MonsterKnow::rolled_seen`]): a Louse that
//! opens with another move, and under Runic Dome every Louse until it bites, holds an amount
//! the player cannot tell. For every such monster ([`unseen_roll`]: the dead ones too) a world
//! holds a value drawn uniformly from the values the public state leaves possible, by a
//! generator of this module's own (`ROLL_SALT`, the seed and the monster's spawn ordinal:
//! never a game stream, and never a function of the true amount). The possible values are the
//! whole range, except while the attack's intent is on screen with a number that does not
//! tell the base (the player's Intangible; a rounding that merges two bases): then they are
//! the values that display that number, so the screen stays as it is. "On screen" is what the
//! observation asks before it shows an intent ([`abstract_monster::intent_drawn`]: the monster
//! neither dying, dead nor escaping, the room in combat, the player alive, no Runic Dome: a
//! Louse that died holding a bite shows nothing, so its amount is drawn from the whole
//! range), and the number is read from the screen's own field (`intentDmg`), never computed
//! from the amount: the candidates are a function of what is on screen. The amount is written
//! everywhere the game holds it ([`set_rolled`]): the class's field, the entry of the
//! monster's `damage` list (its base, and its `output` as `applyPowers` computes it), the
//! held move when it is that attack, every outcome of a belief about the monster (the move's
//! base damage and the outcome's fields), and the intent's copies (their base; the number by
//! `createIntent`). It is drawn before the hidden moves, so a move sampled from the belief
//! carries the world's amount.
//!
//! **A waiting autoplay's target** (2026-12-28; notes/design.md "Hand selects as roots of a
//! combat round"). What plays the draw pile's top card (Distilled Chaos, Mayhem, Havoc) rolls
//! that card's random target when it queues the play, not when the card is played, and the play
//! can wait behind an open select (the first of a Distilled Chaos's three is a Survivor; Mayhem's
//! behind Gambling Chip's or Tools of the Trade's discard): the target is then decided and shown
//! nowhere ([`crate::know::HiddenTarget`], with the citations). Each such play carries the
//! monsters it was rolled over, and a world draws its target again uniformly over them
//! ([`waiting_targets`]; `TARGET_SALT`: never a game stream), whether it still waits as an action
//! or in the card queue. **The monsters at the roll, not those alive now:** the player knows who
//! lived when the potion, the power or the card was used and learns nothing of the target while
//! the play waits, so a monster that has died since is as likely the target as any other, and in
//! that world a card that aims is not played, as it can happen in the game. No target (nobody
//! alive at the roll) stays none. The plays' draws are independent, as the game's rolls are. **A
//! public target is kept:** a card the player aimed, and a queued copy (Double Tap, Burst,
//! Amplify, Duplication, Echo Form, Necronomicon), whose target is the original's: the copy waits
//! behind the original alone, which has shown it by the time a select opens, an autoplayed
//! original included ("Known gaps" has the one exception). Omniscience's plays roll when they are
//! played (`randomTarget`) and hold nothing before. Only a root at a select in the middle of an
//! effect meets any of this (no action is queued at a card-play decision); in a game with no such
//! play nothing is drawn, and the other redraws are the same either way.
//!
//! **Determinization is a function of the seed and the public history alone.** The unknown
//! draw cards are first put in a canonical order (by handle, which creation order makes public),
//! then permuted uniformly by a generator seeded from the seed; a hidden move is drawn from its
//! belief by the seed and the monster's ordinal, an unseen rolled amount from its possible
//! values likewise, a waiting autoplay's target from the monsters it was rolled over by the seed
//! and its place in the queues; the run state is rebuilt from
//! the records and `S_D`. So two games that differ only in hidden state determinize to the same
//! game, which is what lets a test permute the hidden state and require the same search output.
//! Allocation-free in steady state: the lists and pools are regenerated in place, the chest,
//! shop and event re-rolls reuse their objects, and the scratch buffers hold the temporaries.
//!
//! **Two exceptions under Runic Dome**, where a world keeps a trace of a hidden roll that no
//! play reads:
//! - *`aiRng`'s counter.* A roll's inner draws are hidden with its move (Jaw Worm's coin after a
//!   roll of 25-54), and the world's `aiRng` is `new Random(S_D + floor)` at the true counter,
//!   so two games whose hidden rolls took paths of other lengths hold worlds whose later rolls
//!   are drawn one position apart: every position is a fresh uniform draw, so no world shows a
//!   move more often for it, but the two worlds are not the same bytes.
//! - *The history's superseded entries.* A move that was set and replaced before its turn (a
//!   roll that Reactive rolled again; a move a trigger's set replaced) was never executed and
//!   never shown, and its byte stays in `moveHistory` below the last entry, as rolled. The
//!   entry right below the current move is one a script can read (`lastMoveBefore`,
//!   `lastTwoMoves`), so no constant put there is sound for every script, and a sample needs
//!   the joint distribution of the replaced move and the current one, which the belief (the
//!   mixture's marginal, `crate::move_dist`'s limit (a)) does not hold; entries deeper than
//!   that no script reads again, but which of them were never executed is not recorded. **No
//!   script of the game reads such an entry today:** `lastMoveBefore`'s users (Snake Plant,
//!   Champ, Gremlin Nob) have no set before their turn; `lastTwoMoves(x)` is false unless the
//!   last entry is `x`, the last entry over a replaced move is a reroll's or a trigger's, the
//!   one class that rolls again before its turn (Writhing Mass, Reactive) reads `lastMove`
//!   alone, and a trigger's move (SPLIT, STUNNED, COUNT, OPEN, REBIRTH, CLOSE_UP) is none a
//!   script tests with `lastTwoMoves`. A class that did read one would roll its next move in a
//!   world from the true replaced move, and the real game's own belief would be conditioned on
//!   it (`crate::move_dist`'s limit (a): the same case). `tests/it/dome_worlds.rs` compares the
//!   worlds of twins with these entries blanked.
//!
//! **Known gaps** (notes/design.md "Learning approach"): an unseen rolled amount is drawn from
//! its whole range even where an earlier number narrowed it without telling it (a Darkling's
//! Nip shown as 6 under Weak is 8 or 9: once that intent is gone a world may hold any value of
//! the range; knowledge lost, nothing hidden shown), and it stays as rolled in a group kept
//! past its room's powers ([`unseen_roll`]); the monsters an event builds in its constructor
//! before their fight stay as rolled
//! (their HP on `monsterHpRng`: Masked Bandits' bandits, J:events/city/MaskedBandits.java:33,
//! Mysterious Sphere's Orb Walkers, J:events/beyond/MysteriousSphere.java:29, as Dead
//! Adventurer's elite) until the event's own `determinize` rebuilds them, and the rewards a
//! combat event adds to `room.rewards` before its fight, hidden until the reward screen: the gold
//! rolled on `miscRng` (Dead Adventurer, Mushrooms, Masked Bandits, Mysterious Sphere) and the
//! relics drawn from the pools (Dead Adventurer's `returnRandomRelicTier()` relic, Colosseum's rare
//! and uncommon, Mind Bloom's rare, Mysterious Sphere's screenless rare; J:events/exordium/
//! DeadAdventurer.java:134-136, city/Colosseum.java:60-62, beyond/MindBloom.java:70,
//! beyond/MysteriousSphere.java:64-69): a root inside such a fight keeps the true amounts and
//! relics (a line that wins it sees them); under Runic Dome a monster's move that
//! [`dome_refusal`] names stays as rolled (the env refuses such a root). Act 1's
//! `bossList` past the public boss is rebuilt without its record (dead state there; a boss
//! start's inserted head is not put back). A boss chest's three relics are left (public once its
//! screen opened; the env opens it before any decision).
//! **Autoplayed Just Lucky** (the Watcher's): its scry opens before its hit (J:cards/purple/
//! JustLucky.java:40-43), so while the grid is up the `DamageAction` behind it (and a copy's
//! queue item, Double Tap's or Duplication's) holds the autoplay's random target before the player
//! has seen it, and every world keeps the true one. No other card that aims opens a select before
//! its effect on the target. (A card that takes no target can wait or be in play with a rolled one
//! too, in its `UseCardAction` and a copy's queue item: as rolled in every world, and read by
//! nothing that plays.)
//! **A random card made at the turn's start:** Magnetism, Hello World and Creative AI draw their
//! card in `atStartOfTurn` and queue the action that shows it (J:powers/MagnetismPower.java:31,
//! HelloPower.java:32, CreativeAIPower.java:28). Behind the scry of a Foresight applied before them
//! (J:powers/watcher/ForesightPower.java:36) that card is decided and not shown, and stays as
//! rolled.

use crate::Game;
use crate::actions::Action;
use crate::characters::abstract_player::has_relic;
use crate::content::{self, ActMonsterLists};
use crate::creature::Creature;
use crate::dungeons::{abstract_dungeon, the_ending};
use crate::events;
use crate::game::{ListRecord, Stop};
use crate::generated::enums::{RelicTier, RoomPhase};
use crate::generated::ids::{EncounterId, MonsterId, RelicId};
use crate::generated::lists::Weighted;
use crate::generated::relics::RelicLibrary;
use crate::helpers::seed_helper;
use crate::know::HiddenTarget;
use crate::monsters::{self, MonRef, Monster, abstract_monster};
use crate::move_dist::{self, MoveDist, NowSource};
use crate::rewards::chests::{self, ChestKind, RelicReward};
use crate::rewards::reward_item::{HiddenDraw, RelicDraw};
use crate::rng::{JavaUtilRandom, Stream, StsRandom, java_shuffle};
use crate::rooms::RoomClass;
use crate::shop::merchant;
use crate::{rng, site};

/// `splitmix64`'s increment and mixer: the generator of the permutation and the run seed. Not
/// the game's RNG (whose draws the lockstep trace records): a plain 64-bit generator that never
/// touches a game stream.
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n` (`n >= 1`): the high half of a 64 × 64-bit product, whose bias is `n /
    /// 2^64`.
    fn below(&mut self, n: u64) -> u64 {
        ((self.next() as u128 * n as u128) >> 64) as u64
    }
}

const PERMUTATION_SALT: u64 = 0x6465_7465_726d_5f70; // "determ_p"
const RUN_SALT: u64 = 0x6465_7465_726d_5f73; // "determ_s"
const MOVE_SALT: u64 = 0x6465_7465_726d_5f6d; // "determ_m"
const ROLL_SALT: u64 = 0x6465_7465_726d_5f72; // "determ_r"
const TARGET_SALT: u64 = 0x6465_7465_726d_5f74; // "determ_t"

/// The run seed `S_D` of determinization seed `seed` (module docs): never shown or exported
/// (a pool slot writes no export line). Not a trial-name seed (`helpers::seed_helper`, which
/// the real game's Embark replaces), so the determinized state is a run the real game could
/// have.
pub fn run_seed(seed: u64) -> i64 {
    let mut r = Gen(seed ^ RUN_SALT);
    loop {
        let s = r.next() as i64;
        if !seed_helper::is_trial_seed(s) {
            return s;
        }
    }
}

/// The act whose dungeon `g` holds (1 Exordium, 2 TheCity, 3 TheBeyond, 4 TheEnding): `actNum`,
/// except a combat scenario's (`stop = combat_end`), whose run is the seed's Exordium whatever
/// the spec's act (protocol.md §4.5: an Act-2, 3 or 4 combat scenario, the env's Act-2 exam,
/// keeps the run's Exordium; nothing in its fight reads the lists).
pub(crate) fn dungeon_act(g: &Game) -> i32 {
    if g.cfg.stop == Stop::CombatEnd {
        1
    } else {
        g.act_num
    }
}

/// Whether [`determinize`] regenerates `g`'s hidden state: a dungeon of Acts 1-4 (TheEnding's,
/// Act 4, behind the final act, since A4-E).
pub fn supports(g: &Game) -> bool {
    (1..=4).contains(&dungeon_act(g))
}

/// Resamples the hidden state of `g` from `seed` (module docs): in combat the draw pile's cards
/// at the positions `g.know.draw` does not know get a uniformly random order over those
/// positions (none under Frozen Eye, which shows the whole pile); a base damage a monster rolled
/// at construction and the player has not seen is drawn again ([`unseen_roll`]); under Runic
/// Dome each monster's current move that the player's belief leaves open is drawn from that
/// belief ([`samples_move`]); a waiting autoplay's random target is drawn again from the monsters
/// it was rolled over ([`waiting_targets`]); then [`determinize_run`]. Nothing public moves: the
/// known draw positions keep their cards, and every other pile, the player, the queues but such a
/// target, the screens, the tracker and everything of the monsters but a hidden move and an unseen
/// amount are untouched.
pub fn determinize(g: &mut Game, seed: u64) {
    debug_assert!(
        g.know.draw.check(&g.player.draw).is_ok(),
        "the tracker disagrees with the draw pile: {:?}",
        g.know.draw.check(&g.player.draw)
    );
    if !has_relic(g, RelicId::FrozenEye) {
        permute_unknown(g, seed);
    }
    redraw_unseen_rolls(g, seed);
    if g.mons.hidden {
        sample_hidden_moves(g, seed);
    }
    redraw_waiting_targets(g, seed);
    determinize_run(g, seed);
}

// ---------------------------------------------------------------------------------------------
// The waiting autoplays' targets (module docs).

/// The random targets that wait in the queues and that no screen has shown (module docs): of each
/// such play its record (the monsters the roll was over) and the target it holds, the actions
/// first, then the card queue, each in its order (public: the player saw the plays queued).
pub fn waiting_targets(g: &Game) -> impl Iterator<Item = (&HiddenTarget, Option<MonRef>)> {
    let monster = |t: Option<Creature>| t.and_then(|c| c.monster());
    let actions = g.am.actions.iter().chain(&g.am.pre_turn_actions);
    actions
        .filter_map(move |a| match a {
            Action::PlayTopCard(p) => Some((&p.rolled, monster(p.base.target))),
            Action::NewQueueCard(q) => Some((&q.rolled, monster(q.base.target))),
            _ => None,
        })
        .chain(g.am.card_queue.iter().map(|q| (&q.rolled, q.monster)))
        .filter(|(t, _)| !t.pool().is_empty())
}

/// The targets of [`waiting_targets`] drawn, one after another in its order, from a generator of
/// this module's own, each uniformly over its record's monsters: `getRandomMonster(null, true,
/// …)`'s own rule at the roll. Without such a play nothing is drawn and nothing written.
fn redraw_waiting_targets(g: &mut Game, seed: u64) {
    let mut r = Gen(seed ^ TARGET_SALT);
    let mut draw = |t: &HiddenTarget| {
        let pool = t.pool();
        (!pool.is_empty()).then(|| pool[r.below(pool.len() as u64) as usize])
    };
    let am = &mut g.am;
    for a in am.actions.iter_mut().chain(&mut am.pre_turn_actions) {
        let (t, target) = match a {
            Action::PlayTopCard(p) => (&p.rolled, &mut p.base.target),
            Action::NewQueueCard(q) => (&q.rolled, &mut q.base.target),
            _ => continue,
        };
        if let Some(m) = draw(t) {
            *target = Some(Creature::Monster(m));
        }
    }
    for q in am.card_queue.iter_mut() {
        if let Some(m) = draw(&q.rolled) {
            q.monster = Some(m);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The base damages rolled at construction (module docs).

/// The base damage monster `mo` rolled at construction and the player has not seen, as a world
/// draws it again (module docs): the class's roll, and the values of its range that the public
/// state leaves possible (bit `i` is the value `lo + i`; the true one is always among them).
/// `None` for a class that rolls none, for an amount the player has seen
/// ([`crate::monsters::MonsterKnow::rolled_seen`]), and in a group kept past its room's powers
/// (the monsters of a fight the player fled, once the next room cleared the powers: nothing
/// reads them again, and `applyPowers` could not). **A function of the public state alone**,
/// the same in every world: the candidates of an attack whose intent is on screen
/// ([`abstract_monster::rolled_on_screen`]: drawn, so never a dead monster's) are read from the
/// screen's own number (`intentDmg`), never computed from the amount. [`crate::world`] digests
/// such an amount, and the determinizer, the tests' twins and the validator all ask this.
pub fn unseen_roll(g: &Game, mo: &Monster) -> Option<(monsters::RolledDamage, u8)> {
    if mo.know.rolled_seen {
        return None;
    }
    let r = monsters::rolled_damage(g, mo.id)?;
    if !mo
        .c
        .powers
        .iter()
        .chain(&g.player.c.powers)
        .all(|&p| g.powers.holds(p))
    {
        return None;
    }
    let all = ((1u32 << r.values()) - 1) as u8;
    // The attack's intent on screen: its number is public, and it stays.
    if !abstract_monster::rolled_on_screen(g, mo, r) {
        return Some((r, all));
    }
    let shown = mo.intent_dmg;
    let mut c = 0u8;
    for i in 0..r.values() {
        if abstract_monster::displayed_damage(g, mo.r, r.lo + i as i32) == shown {
            c |= 1 << i;
        }
    }
    // (The screen is fresh at a decision: every change of a power or a stance runs
    // `applyPowers`, so the number is the one the amount displays now and the amount is a
    // candidate. A number no value displays would be a stale screen: nothing is known from it,
    // and nothing narrows the range.)
    debug_assert!(
        c >> (mo.damage[r.slot].base - r.lo) & 1 != 0,
        "{:?}: the number on screen ({shown}) is not the rolled attack's now",
        mo.id
    );
    Some((r, if c == 0 { all } else { c }))
}

/// Makes `v` the base damage monster `m` rolled at construction (`r`, its class's roll)
/// everywhere the game holds it (module docs): the class's field, the `damage` entry (the
/// base, and the `output` `applyPowers` computes for it now), the held move when it is that
/// attack, every outcome of a belief about the monster, and, when the intent's copies are that
/// attack's, the copies by `createIntent`. Not a read of a line: the marks stay as they were.
/// The game as it would stand had the constructor rolled `v`, but for an `output` that
/// `applyPowers` has not refreshed since the powers last changed (it is refreshed here; no
/// state the tests meet holds one).
pub fn set_rolled(g: &mut Game, m: MonRef, r: monsters::RolledDamage, v: i32) {
    debug_assert!((r.lo..=r.hi).contains(&v), "{v} outside {r:?}");
    let info = abstract_monster::output_of(g, m, r.slot, v);
    let mo = g.mons.get_mut(m);
    *monsters::rolled_field(&mut mo.ai).expect("a class that rolls a base damage") = v;
    mo.damage[r.slot] = info;
    let mut held = false;
    if let Some(mv) = &mut mo.move_
        && mv.next_move == r.mv
    {
        mv.base_damage = v;
        held = mo.next_move == r.mv;
    }
    // The intent's copies of that attack (`createIntent` below writes them again when the held
    // move is the attack; copies of an older intent of it, under a move set since with no
    // `createIntent`, keep their number: no state at a decision holds such copies).
    if mo.next_move == r.mv {
        mo.intent_base_dmg = v;
    }
    for b in g.mons.beliefs.iter_mut().filter(|b| b.m == m) {
        for o in b.dist.iter_mut() {
            if let Some(f) = monsters::rolled_field(&mut o.ai) {
                *f = v;
            }
            if o.mv.next_move == r.mv {
                o.mv.base_damage = v;
            }
        }
    }
    if held {
        let marks = g.world;
        abstract_monster::create_intent(g, m);
        g.world = marks;
    }
}

/// The unseen rolled amounts drawn (module docs): every monster of [`unseen_roll`], the group's
/// list and the monsters a queued spawn holds, the dead ones too (an amount a monster died
/// without showing, left as rolled, would tell two games of one public history apart). Each
/// draws from its own generator, so a monster's draw does not depend on which others are
/// there, and uniformly over its candidates.
fn redraw_unseen_rolls(g: &mut Game, seed: u64) {
    let n = g.mons.list.len();
    for i in 0..n + g.mons.pending.len() {
        let mo = if i < n {
            &g.mons.list[i]
        } else {
            &g.mons.pending[i - n]
        };
        let Some((r, cands)) = unseen_roll(g, mo) else {
            continue;
        };
        let m = mo.r;
        let mut draw = Gen(seed ^ ROLL_SALT);
        draw.0 = draw
            .next()
            .wrapping_add((m.0 as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let k = draw.below(cands.count_ones() as u64) as usize;
        let bit = (0..r.values())
            .filter(|i| cands >> i & 1 != 0)
            .nth(k)
            .expect("a candidate: the true amount is one");
        set_rolled(g, m, r, r.lo + bit as i32);
    }
}

// ---------------------------------------------------------------------------------------------
// Under Runic Dome: the monsters' current moves (module docs).

/// Whether the current move of monster `m` is one a world samples (module docs): the group
/// records beliefs, the player holds Runic Dome, and the belief about `m`'s move has more than
/// one outcome for a move not yet executed. A function of public knowledge alone (the belief
/// and the relics), so it answers the same in every world; `crate::world` marks a read of such
/// a move and digests it. (Of these [`determinize`] leaves as rolled the ones [`dome_refusal`]
/// names.)
pub fn samples_move(g: &Game, m: MonRef) -> bool {
    g.mons.hidden
        && g.mons
            .beliefs
            .iter()
            .any(|b| b.m == m && !b.executed && b.dist.len() > 1)
        && move_dist::hides_intents(g)
}

/// Whether a world can hold another outcome of the open belief `d` about `mo`'s move (module
/// docs, "What is refused", one monster's part): an exact belief of an audited class whose
/// intent's copies are an outcome's.
fn drawable(mo: &Monster, d: &MoveDist) -> bool {
    !d.inexact
        && !d.ai_conflict
        && monsters::move_dist_audited(mo.id)
        && intent_is_an_outcomes(mo, d)
}

/// Whether [`determinize`] draws monster `m`'s current move again: [`samples_move`], and the
/// move is one it can draw soundly (else it is left as rolled, and [`dome_refusal`] names the
/// monster while it faces the player). The tests' twins move exactly these.
pub fn draws_move(g: &Game, m: MonRef) -> bool {
    samples_move(g, m)
        && monster(g, m).is_some_and(|mo| {
            g.mons
                .beliefs
                .iter()
                .any(|b| b.m == m && drawable(mo, &b.dist))
        })
}

/// Why [`determinize`] cannot give a fight under Runic Dome a sound world (module docs, "What is
/// refused"), naming the monster's class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DomeRefusal {
    /// A live monster holds a move this game did not see set under Runic Dome
    /// ([`NowSource::Unrecorded`]): there is no belief to draw from.
    Unrecorded(MonsterId),
    /// A live monster of a class whose move distributions nobody has audited
    /// ([`monsters::move_dist_audited`]).
    Unaudited(MonsterId),
    /// The belief about a live monster's move is not exact ([`MoveDist::inexact`]: the probe
    /// hit a bound), or two paths to one of its moves left different AI fields
    /// ([`MoveDist::ai_conflict`]).
    Inexact(MonsterId),
    /// A live monster's intent is no outcome's of the belief about its move (a set with no
    /// `createIntent` since; [`intent_is_an_outcomes`]).
    StaleIntent(MonsterId),
}

impl std::fmt::Display for DomeRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DomeRefusal::Unrecorded(id) => write!(
                f,
                "this game did not see {}'s move set under it (a state loaded mid-fight \
                 records from the next set on): no belief to draw a move from",
                id.java_id()
            ),
            DomeRefusal::Unaudited(id) => write!(
                f,
                "the move distributions of {} are not audited yet (crate::move_dist)",
                id.java_id()
            ),
            DomeRefusal::Inexact(id) => {
                write!(f, "the belief about {}'s move is not exact", id.java_id())
            }
            DomeRefusal::StaleIntent(id) => write!(
                f,
                "{}'s intent is no outcome's of the belief about its move (a set with no \
                 createIntent since)",
                id.java_id()
            ),
        }
    }
}

/// The monster object `m` of the current group (listed or pending), if it is there.
pub(crate) fn monster(g: &Game, m: MonRef) -> Option<&Monster> {
    g.mons
        .list
        .iter()
        .chain(&g.mons.pending)
        .find(|mo| mo.r == m)
}

/// Whether a monster still faces the player with a move: in the fight, neither dying nor
/// escaping ([`move_dist::now`]'s own test).
fn faces_player(mo: &Monster) -> bool {
    mo.move_.is_some() && !mo.c.is_dying && !mo.c.is_dead && !mo.c.is_escaping && !mo.escaped
}

/// Whether the intent's copies (`nextMove`, `intent`, `intentBaseDmg`) are those `createIntent`
/// makes of some outcome of the belief `d` about the monster's move: the test that a sampled
/// move's intent can be created in place of the one that is there.
///
/// **A test on public knowledge alone**, so that neither the refusal nor the draw depends on
/// the hidden move. The copies are the hidden move's own when `createIntent` ran since its set
/// (then they are an outcome's, whatever the move: the answer is yes), and otherwise an older
/// intent's, of a move that was shown or executed. Comparing them with `move_` instead would
/// answer by the hidden move in that second case. **That case is not reached at a decision
/// today:** a roll's intent is created with it (a spawn's, Writhing Mass's) or by the
/// `showIntent` of the next turn, which runs in the pass that ends the monsters' turn, before
/// any start-of-turn action can open a decision (`vfx::player_turn_effect`, built by the turn's
/// `DrawCardAction`); a set later in the player's turn is a trigger's, certain. If a decision
/// ever falls between a hidden roll and its `showIntent`, an older intent that happens to be an
/// outcome's passes this test, and the draw would then create the sampled move's intent early:
/// the copies must then stay as they are and `move_` alone be sampled, which needs a record of
/// whether the intent was created since the set.
fn intent_is_an_outcomes(mo: &Monster, d: &MoveDist) -> bool {
    d.iter().any(|o| {
        o.mv.next_move == mo.next_move
            && o.mv.intent == mo.intent
            && o.mv.base_damage == mo.intent_base_dmg
    })
}

/// Whether monster `m` holds a move this game has no belief about under Runic Dome (the mark
/// of an unrecorded move, `crate::move_dist`: a state read in the middle of a fight, until the
/// monster's turn): the player never saw it, and no world samples it.
pub fn unseen_move(g: &Game, m: MonRef) -> bool {
    g.mons.hidden
        && g.mons
            .beliefs
            .iter()
            .any(|b| b.m == m && b.dist.is_empty() && !b.executed)
        && move_dist::hides_intents(g)
}

/// The first reason [`determinize`] cannot make a sound world of `g` under Runic Dome, if any
/// (module docs, "What is refused"): asked in a fight (the room in COMBAT) while the player holds
/// Runic Dome, over the monsters that face the player, the listed ones first. `None` without
/// Runic Dome and out of combat: nothing of this module is refused there.
pub fn dome_refusal(g: &Game) -> Option<DomeRefusal> {
    if g.room.phase != RoomPhase::Combat || !move_dist::hides_intents(g) {
        return None;
    }
    let mut d = MoveDist::new();
    for mo in g.mons.list.iter().chain(&g.mons.pending) {
        if !faces_player(mo) {
            continue;
        }
        match move_dist::now(g, mo.r, &mut d) {
            NowSource::Unrecorded => return Some(DomeRefusal::Unrecorded(mo.id)),
            NowSource::Belief => {}
            // (Not reached: a monster that faces the player under Runic Dome.)
            NowSource::None | NowSource::Shown => continue,
        }
        if !monsters::move_dist_audited(mo.id) {
            return Some(DomeRefusal::Unaudited(mo.id));
        }
        if d.inexact || d.ai_conflict {
            return Some(DomeRefusal::Inexact(mo.id));
        }
        if samples_move(g, mo.r) && !intent_is_an_outcomes(mo, &d) {
            return Some(DomeRefusal::StaleIntent(mo.id));
        }
    }
    None
}

/// The hidden moves drawn (module docs): every monster of [`samples_move`], in the beliefs'
/// order, the dead ones too (a move a monster died holding was never shown: left as rolled it
/// would tell two games of one public history apart). Each draws from its own generator, so
/// the monsters are independent and a monster's draw does not depend on which others are
/// there. Where [`dome_refusal`] would refuse, the monster is left as rolled. Then the display
/// fields of every move with no damage number that is public or was just drawn
/// ([`clear_stale_display`]).
fn sample_hidden_moves(g: &mut Game, seed: u64) {
    if !move_dist::hides_intents(g) {
        return;
    }
    for i in 0..g.mons.beliefs.len() {
        let b = &g.mons.beliefs[i];
        // (The mark of an unrecorded move: nothing is known, nothing is touched.)
        if b.dist.is_empty() && !b.executed {
            continue;
        }
        let m = b.m;
        let Some(mo) = monster(g, m) else {
            continue;
        };
        // An executed move and a certain one are public as they stand.
        let public = b.executed || b.dist.len() == 1;
        if !public {
            if !drawable(mo, &b.dist) {
                continue;
            }
            // (A copy on the stack: `as_if` writes the monster the belief sits beside.)
            let dist = b.dist.clone();
            let mut r = Gen(seed ^ MOVE_SALT);
            r.0 = r
                .next()
                .wrapping_add((m.0 as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            // 53 uniform bits against the cumulative probabilities (their total is 1 for a
            // roll; a distribution that lost mass is scaled).
            let u = (r.next() >> 11) as f64 * (1.0 / (1u64 << 53) as f64) * dist.total();
            let mut acc = 0.0;
            let mut pick = None;
            for o in dist.iter() {
                pick = Some(o);
                acc += o.p;
                if u < acc {
                    break;
                }
            }
            let a = pick.expect("a belief of two or more outcomes");
            move_dist::as_if(g, m, &dist, a);
            abstract_monster::create_intent(g, m);
        }
        clear_stale_display(g.mons.get_mut(m));
    }
}

/// `createIntent` writes `intentDmg`, `intentMultiAmt` and `isMultiDmg` for a move with a damage
/// number alone, so under a move with none they hold whatever intent was created last: a
/// hidden move's, where a sample or a trigger's certain set replaced one nobody saw. No game
/// logic reads them under such a move (`takeTurn` reads the `damage` list), and the observation
/// shows no intent under Runic Dome: they go back to `Monster::base`'s values, an intent that
/// never showed a number.
fn clear_stale_display(mo: &mut Monster) {
    if mo.move_.is_some_and(|mv| mv.base_damage <= -1) {
        mo.intent_dmg = -1;
        mo.intent_multi_amt = 0;
        mo.is_multi_dmg = false;
    }
}

/// The run-level determinizer (module docs): `Game::seed` and every stream as `loadSeeds` with
/// the run seed [`run_seed`]`(seed)` would build them at the streams' counters, with the hidden
/// run state regenerated by the game's own code on the streams' early positions. Nothing public
/// moves.
pub fn determinize_run(g: &mut Game, seed: u64) {
    // Not Java state either (`crate::world`): the regeneration below runs the game's own
    // generators, whose draws and pops are not a line's reads; the marks are put back at the end.
    let marks = g.world;
    let s = run_seed(seed);
    let floor_seed = s.wrapping_add(g.floor_num as i64);
    let counters: [i32; 13] = Stream::ALL.map(|st| g.rng.get(st).counter);
    let unseeded_c = g.rng.logic_unseeded.counter;
    let neow = g.rng.neow.map(|r| r.counter);
    // generateSeeds (:379-393) and the per-floor reseed (:1864-1868) with S_D: every stream at
    // its first position.
    // (crate::rng::fix::base: the game's seeds, `s` and `floor_seed`, or the RNG Fix mod's when it is on.)
    for st in Stream::ALL {
        *g.rng.get_mut(st) = StsRandom::new(crate::rng::fix::base(s, st, g.floor_num));
    }
    g.rng.map = map_rng(g, s);
    g.rng.logic_unseeded = StsRandom::new(floor_seed ^ 0x5EED_C0DE);
    g.seed = s;
    // The regeneration, in the constructors' order: each earlier act's generateMonsters and
    // initializeBoss (their monsterRng draws only), then the act's own generateMonsters and
    // initializeBoss (both on monsterRng), Exordium's initializeRelicList (relicRng); then the
    // room's objects. The records are the public history's, but for the relic keys the
    // regeneration's draws pop and `canSpawn` rejects (an unseen stock's, a hidden reward
    // relic's): each joins `rejected` once, as the determinized world's own history, so a key
    // the draw dropped stays possible and a second determinization conditions on the same
    // pool set as the first (idempotence). Room for them is made here, so a warm call does not
    // allocate.
    g.det.recording = false;
    if g.det.rejected.capacity() - g.det.rejected.len() < 8 {
        g.det.rejected.reserve(16);
    }
    regenerate_lists(g);
    regenerate_boss_list(g);
    regenerate_relic_pools(g);
    redraw_hidden_reward_relics(g);
    chests::redetermine(g);
    // (Before an unseen stock's regeneration: its rarity rolls read the counter.)
    redetermine_hidden_card_roll(g);
    if g.room.class == RoomClass::ShopRoom
        && g.room
            .shop
            .is_some_and(|sh| sh.merchant.is_some() && !sh.screen_opened)
    {
        merchant::regenerate_stock(g);
    }
    // The colorless pool's order (`returnColorlessCard`'s in-place shuffles: their seeds are
    // hidden) back to the built order, a function of public facts alone, before Match and Keep's
    // re-roll shuffles it again. Not the real game with seed S_D, which would hold the act's
    // earlier shuffles redone (track R's to refine; each shuffle with a fresh seed is uniform
    // whatever order it starts from).
    g.colorless_order = crate::dungeons::abstract_dungeon::ColorlessOrder::default();
    events::determinize(g);
    redraw_hidden_reward_gold(g);
    redetermine_hidden_potion_roll(g);
    g.det.recording = true;
    // loadSeeds (:395-415): every stream at its counter, or past the regeneration's draws.
    // `monsterRng` is drawn only by the lists' generation and the boss shuffle (every act's
    // constructor and the refills), so its counter is the hidden rejection history: the
    // regeneration's own end state is the real game's with seed S_D, and the fresh-run
    // identity holds. `mapRng` is the act's `new Random(S_D + …)` at counter 0 ([`map_rng`]):
    // after the map only the burning elite's hidden buff roll reads it (module docs), drawn
    // again here.
    for (i, st) in Stream::ALL.iter().enumerate() {
        if matches!(st, Stream::MapRng | Stream::MonsterRng) {
            continue;
        }
        let k = g.rng.get(*st).counter;
        let base = crate::rng::fix::base(s, *st, g.floor_num);
        *g.rng.get_mut(*st) = StsRandom::with_counter(base, counters[i].max(k));
    }
    g.rng.logic_unseeded = StsRandom::with_counter(floor_seed ^ 0x5EED_C0DE, unseeded_c);
    g.rng.neow = neow.map(|c| StsRandom::with_counter(crate::rng::fix::neow_base(s), c));
    g.world = marks;
}

/// `mapRng` as the act's constructor seeds it, from run seed `s`: Exordium's `new Random(seed +
/// actNum)` (J:dungeons/Exordium.java:50; also a combat scenario's of any act, SetupOp step 0's
/// rule, b133), TheCity's `seed + actNum * 100` (J:dungeons/TheCity.java:38), TheBeyond's
/// `seed + actNum * 200` (J:dungeons/TheBeyond.java:36), TheEnding's `seed + actNum * 300`
/// (J:dungeons/TheEnding.java:41, drawn by nothing): int products widened, wrapping long sums.
fn map_rng(g: &Game, s: i64) -> StsRandom {
    let a = g.act_num;
    StsRandom::new(match dungeon_act(g) {
        2 => s.wrapping_add(a.wrapping_mul(100) as i64),
        3 => s.wrapping_add(a.wrapping_mul(200) as i64),
        4 => s.wrapping_add(a.wrapping_mul(300) as i64),
        _ => s.wrapping_add(a as i64),
    })
}

/// Colosseum's hidden potion roll (`crate::know`): the mod's public part (the mod less the
/// roll's delta) kept, the roll drawn again as `addPotionToRewards` draws it (J:rooms/
/// AbstractRoom.java:693-699: `potionRng.random(0, 99) >= chance` is no drop, +10) on the
/// determinized `potionRng`, against the chance recorded at the roll (100 under White Beast
/// Statue: a drop, as before).
fn redetermine_hidden_potion_roll(g: &mut Game) {
    let Some(r) = g.know.potion_roll else {
        return;
    };
    let public = g.rng.blizzard_potion_mod.wrapping_sub(r.delta);
    let roll = rng!(
        g,
        PotionRng.random_range(0, 99),
        site!("AbstractRoom#addPotionToRewards")
    );
    let delta = if roll >= r.chance { 10 } else { -10 };
    g.rng.blizzard_potion_mod = public.wrapping_add(delta);
    g.know.potion_roll = Some(crate::know::HiddenPotionRoll {
        delta,
        chance: r.chance,
    });
}

/// The hidden card rarities (`crate::know`, `g.know.card_roll`): the record kept (public facts
/// alone), the counter rebuilt from it: from the counter before the first hidden draw, each
/// hidden rarity rolled again as `rollRarity` rolls it (J:dungeons/AbstractDungeon.java:1707-1711:
/// `cardRng.random(99)` plus the counter) on the determinized `cardRng`, against the bands of the
/// room the draw was in (`getCardRarity`'s, recorded), moving the counter as `getRewardCards`
/// does (:1545-1557: a COMMON −1 to the floor, a RARE back to 5), then the shown COMMONs after
/// the draw. Only the rarity rolls: the hidden cards themselves and their upgrade rolls move no
/// counter.
fn redetermine_hidden_card_roll(g: &mut Game) {
    let Some(r) = g.know.card_roll else {
        return;
    };
    let c = r.replay(|d, c| {
        let roll = rng!(g, CardRng.random(99), site!("AbstractDungeon#rollRarity"));
        crate::rooms::abstract_room::rarity_in_bands(roll.wrapping_add(c), d.rare, d.uncommon)
    });
    g.rng.card_blizz_randomizer = c;
}

/// The unknown cards in canonical order, permuted, and written back over the unknown positions.
fn permute_unknown(g: &mut Game, seed: u64) {
    let mut hidden = std::mem::take(&mut g.scratch.cards);
    hidden.clear();
    hidden.extend(
        g.player
            .draw
            .iter()
            .copied()
            .filter(|&c| !g.know.draw.is_known(c)),
    );
    hidden.sort_unstable();
    let mut r = Gen(seed ^ PERMUTATION_SALT);
    for i in (1..hidden.len()).rev() {
        let j = r.below(i as u64 + 1) as usize;
        hidden.swap(i, j);
    }
    let mut next = hidden.iter().copied();
    for slot in &mut g.player.draw {
        if !g.know.draw.is_known(*slot) {
            *slot = next.next().expect("one hidden card per unknown position");
        }
    }
    debug_assert!(next.next().is_none());
    hidden.clear();
    g.scratch.cards = hidden;
}

// ---------------------------------------------------------------------------------------------
// The encounter lists (design §2.3 item 1).

/// Which of `generateMonsters`' loops produces generation index `idx` of an act's `monsterList`
/// whose weak loop rolls `weak` entries (J:dungeons/Exordium.java:102-134, TheCity.java:84-117,
/// TheBeyond.java:81-114): the weak ones (3 in Exordium, 2 later), the first strong with the
/// exclusions keyed on the last weak entry, then twelve strong; `None` past the act start's list
/// (the refill `generateStrongEnemies(12)` on an empty list throws in Java,
/// `exordium::generate_exclusions`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HallwaySlot {
    Weak,
    FirstStrong,
    Strong,
}

pub(crate) fn hallway_slot(weak: u32, idx: u32) -> Option<HallwaySlot> {
    if idx < weak {
        Some(HallwaySlot::Weak)
    } else if idx == weak {
        Some(HallwaySlot::FirstStrong)
    } else if idx <= weak + 12 {
        Some(HallwaySlot::Strong)
    } else {
        None
    }
}

/// The two lists' hidden parts regenerated by the game's own loops from their records
/// ([`ListRecord`]): the list is rebuilt as the seen entries the rules read (`recent`), then one
/// `populateMonsterList` (or `populateFirstStrongEnemy`) call per hidden generation index, each
/// reading the list as it stands; then the seen entries leave again but the live head, the
/// entries popped unseen leave from the front of the hidden part, and a forced head goes back
/// in front as SetupOp step 5 put it (after the generation, outside the rules). The records
/// are restored (the loops count what they append). In Acts 2-4 the earlier acts'
/// constructors drew `monsterRng` first ([`replay_act`]), as a run with seed `S_D` would have;
/// in Act 4 TheEnding's lists follow ([`regenerate_ending_lists`]).
fn regenerate_lists(g: &mut Game) {
    let (mon, eli) = (g.det.monster, g.det.elite);
    let act = dungeon_act(g);
    let mut pool = std::mem::take(&mut g.scratch.weighted);
    for earlier in 1..act {
        replay_act(g, earlier, &mut pool);
        if g.error.is_some() {
            break;
        }
    }
    if g.error.is_none() {
        if act == 4 {
            regenerate_ending_lists(g, &mon, &eli);
        } else {
            let lists = ActMonsterLists::get(act);
            regenerate_hallway(g, &mon, act, &lists, &mut pool);
            if g.error.is_none() {
                regenerate_elites(g, &eli, &lists, &mut pool);
            }
        }
    }
    pool.clear();
    g.scratch.weighted = pool;
    g.det.monster = mon;
    g.det.elite = eli;
}

/// The `monsterRng` draws of act `act`'s constructor in a run with the current seed (an earlier
/// act of the root's: its lists are gone, the stream's position after them is not): its
/// `generateMonsters` (into the game's own lists, which the regeneration then clears) and
/// `initializeBoss`'s one `randomLong` (the shuffle itself is not needed). Under a mask the pools
/// are filtered as the constructor filtered them (`monster_pool_into`).
fn replay_act(g: &mut Game, act: i32, pool: &mut Vec<Weighted>) {
    let lists = ActMonsterLists::get(act);
    g.monster_list.clear();
    g.elite_monster_list.clear();
    abstract_dungeon::monster_pool_into(g, lists.weak, pool);
    abstract_dungeon::populate_monster_list(g, pool, lists.weak_count as i32, false);
    if g.error.is_some() {
        return;
    }
    abstract_dungeon::monster_pool_into(g, lists.strong, pool);
    let Some(exclusions) = act_exclusions(g, act) else {
        return;
    };
    abstract_dungeon::populate_first_strong_enemy(g, pool, exclusions);
    if g.error.is_some() {
        return;
    }
    abstract_dungeon::populate_monster_list(g, pool, 12, false);
    if g.error.is_some() {
        return;
    }
    abstract_dungeon::monster_pool_into(g, lists.elites, pool);
    abstract_dungeon::populate_monster_list(g, pool, 10, true);
    if g.error.is_some() {
        return;
    }
    rng!(g, MonsterRng.random_long(), boss_site(act));
}

/// TheEnding's lists (Act 4): its `generateMonsters` (J:dungeons/TheEnding.java:161-171, three
/// "Shield and Spear" in each list) draws nothing, so the lists are its fixed ones as the rooms
/// left them, a function of the public history alone: the entries handed out leave from the front
/// but a live head, then the entries popped unseen (the boss room's exit pops `monsterList`), as
/// [`finish`] removes them from a regenerated list (the fixed entries stand where the generated
/// ones would; nothing is regenerated, so no `prefix_of`). Rebuilt rather than kept, so a list
/// whose hidden part differs determinizes the same.
fn regenerate_ending_lists(g: &mut Game, mon: &ListRecord, eli: &ListRecord) {
    the_ending::generate_monsters(g);
    let taken = (mon.taken as usize).min(g.monster_list.len());
    finish(&mut g.monster_list, taken, mon);
    let taken = (eli.taken as usize).min(g.elite_monster_list.len());
    finish(&mut g.elite_monster_list, taken, eli);
}

/// `generateExclusions()` of act `act`'s dungeon on the list as it stands
/// ([`content::act_exclusions`]); Java's `monsterList.get(size - 1)` throws on an empty list
/// (`content_missing`, `None`).
fn act_exclusions(g: &mut Game, act: i32) -> Option<&'static [EncounterId]> {
    match g.monster_list.last() {
        Some(&last) => Some(content::act_exclusions(act, last)),
        None => {
            crate::content_missing(
                g,
                "determinize: generateExclusions on an empty monsterList (Java throws)",
            );
            None
        }
    }
}

/// The RNG-trace site of act `act`'s `initializeBoss` draw.
fn boss_site(act: i32) -> &'static str {
    match act {
        1 => site!("Exordium#initializeBoss"),
        2 => site!("TheCity#initializeBoss"),
        _ => site!("TheBeyond#initializeBoss"),
    }
}

/// `recent`'s entries into the cleared list, oldest first: the predecessors the rules read.
fn prefix_of(list: &mut Vec<EncounterId>, rec: &ListRecord) -> usize {
    list.clear();
    list.extend(rec.recent.iter().flatten());
    list.len()
}

/// The seen prefix removed but a generated live head, then the entries popped unseen; then
/// the forced head in front.
fn finish(list: &mut Vec<EncounterId>, prefix: usize, rec: &ListRecord) {
    let keep = rec.generated_head_live() as usize;
    let drop = prefix.saturating_sub(keep);
    list.drain(..drop);
    let unseen = (rec.unseen as usize).min(list.len().saturating_sub(keep));
    list.drain(keep..keep + unseen);
    if let Some(f) = rec.forced {
        list.insert(0, f);
    }
}

fn regenerate_hallway(
    g: &mut Game,
    rec: &ListRecord,
    act: i32,
    lists: &ActMonsterLists,
    pool: &mut Vec<Weighted>,
) {
    let prefix = prefix_of(&mut g.monster_list, rec);
    let mut strong_pool = false;
    for idx in rec.taken..rec.generated {
        let Some(slot) = hallway_slot(lists.weak_count as u32, idx) else {
            crate::content_missing(
                g,
                "determinize: a refilled monsterList (Java's generateExclusions throws on the empty list)",
            );
            return;
        };
        match slot {
            HallwaySlot::Weak => {
                if idx == rec.taken {
                    abstract_dungeon::monster_pool_into(g, lists.weak, pool);
                }
                abstract_dungeon::populate_monster_list(g, pool, 1, false);
            }
            HallwaySlot::FirstStrong => {
                abstract_dungeon::monster_pool_into(g, lists.strong, pool);
                strong_pool = true;
                let Some(exclusions) = act_exclusions(g, act) else {
                    return;
                };
                abstract_dungeon::populate_first_strong_enemy(g, pool, exclusions);
            }
            HallwaySlot::Strong => {
                if !strong_pool {
                    abstract_dungeon::monster_pool_into(g, lists.strong, pool);
                    strong_pool = true;
                }
                abstract_dungeon::populate_monster_list(g, pool, 1, false);
            }
        }
        if g.error.is_some() {
            return;
        }
    }
    finish(&mut g.monster_list, prefix, rec);
}

fn regenerate_elites(
    g: &mut Game,
    rec: &ListRecord,
    lists: &ActMonsterLists,
    pool: &mut Vec<Weighted>,
) {
    let prefix = prefix_of(&mut g.elite_monster_list, rec);
    abstract_dungeon::monster_pool_into(g, lists.elites, pool);
    for _ in rec.taken..rec.generated {
        abstract_dungeon::populate_monster_list(g, pool, 1, true);
        if g.error.is_some() {
            return;
        }
    }
    finish(&mut g.elite_monster_list, prefix, rec);
}

/// `initializeBoss` again (J:dungeons/Exordium.java:173-209, TheCity.java:147-177,
/// TheBeyond.java:141-171: the act's three bosses shuffled on `monsterRng.randomLong()`, then the
/// mask's filter, `blight_helper_initialize`), then the public facts put back
/// ([`regenerate_later_boss_list`] in Acts 2-3). In Act 1 the record as the game applied it: a
/// boss start's encounter inserted at the head (SetupOp step 5's Act 1 rule), else the public
/// boss (`bossKey`) brought to the front, then the boss room's removal of the head
/// (J:rooms/MonsterRoomBoss.java:22). The rest of the list is dead state there (the next act
/// builds its own), rebuilt from the record alone, so that nothing of the true seed or of the
/// hidden head after the boss room (a boss start's shuffled copy of its boss) stays. In Act 4
/// TheEnding's `initializeBoss` (J:dungeons/TheEnding.java:190-195: three "The Heart", no shuffle
/// and no draw, no mask filter) less the boss room's removal: public as a whole.
fn regenerate_boss_list(g: &mut Game) {
    let act = dungeon_act(g);
    g.boss_list.clear();
    if act == 4 {
        the_ending::initialize_boss(g);
        for _ in g.det.boss.removed.into_iter().flatten() {
            if !g.boss_list.is_empty() {
                g.boss_list.remove(0);
            }
        }
        return;
    }
    g.boss_list
        .extend_from_slice(ActMonsterLists::get(act).bosses);
    let seed = rng!(g, MonsterRng.random_long(), boss_site(act));
    java_shuffle(&mut g.boss_list, &mut JavaUtilRandom::new(seed));
    let mask = g.content_mask.as_ref();
    g.boss_list.retain(|&e| mask.is_none_or(|m| m.encounter(e)));
    if act >= 2 {
        regenerate_later_boss_list(g);
        return;
    }
    let rec = g.det.boss;
    if let Some(f) = rec.forced {
        g.boss_list.insert(0, f);
    } else if let Some(key) = g.boss_key
        && let Some(p) = g.boss_list.iter().position(|&e| e == key)
    {
        g.boss_list[..=p].rotate_right(1);
    }
    for _ in rec.removed.into_iter().flatten() {
        if !g.boss_list.is_empty() {
            g.boss_list.remove(0);
        }
    }
}

/// Acts 2-3's `bossList` after the act's shuffle: the public facts of the record
/// ([`crate::game::BossRecord`]) applied as the game applied them. A boss start's encounter is
/// moved to the head (SetupOp step 5 at Acts 2-3: removed first where the list holds it),
/// otherwise the act's boss (the map's, `bossKey`, or the first boss room's) is brought to the
/// front, keeping the others' shuffled order; then each boss room's removal, in order, the head
/// it removed brought to the front first (A20 Act 3's second boss, public from its room on). So
/// the list keeps the length the game's has (A20's double boss reads it,
/// J:ui/buttons/ProceedButton.java:104), and the boss after the current one, hidden until its
/// room, is a uniform draw from the act's remaining bosses.
fn regenerate_later_boss_list(g: &mut Game) {
    let rec = g.det.boss;
    let front = |list: &mut Vec<EncounterId>, e: EncounterId| {
        if let Some(p) = list.iter().position(|&b| b == e) {
            list[..=p].rotate_right(1);
        }
    };
    if let Some(f) = rec.forced {
        if let Some(i) = g.boss_list.iter().position(|&b| b == f) {
            g.boss_list.remove(i);
        }
        g.boss_list.insert(0, f);
    } else if let Some(first) = rec.removed[0].or(g.boss_key) {
        front(&mut g.boss_list, first);
    }
    for r in rec.removed.into_iter().flatten() {
        front(&mut g.boss_list, r);
        if g.boss_list.first() == Some(&r) {
            g.boss_list.remove(0);
        }
    }
    // `goToDoubleBoss` made the head `bossKey` (public from then on) before its room removes
    // it: the list's head stays the boss the game will enter.
    if let Some(k) = g.boss_key
        && !rec.removed.contains(&Some(k))
    {
        front(&mut g.boss_list, k);
    }
}

// ---------------------------------------------------------------------------------------------
// The relic pools (design §2.3 item 3).

/// A set of relic keys on the stack.
struct KeySet([u64; 4]);

const _: () = assert!(RelicId::ALL.len() <= 256, "KeySet holds 256 keys");

impl KeySet {
    fn new() -> KeySet {
        KeySet([0; 4])
    }

    fn insert(&mut self, r: RelicId) {
        let i = r.index();
        self.0[i / 64] |= 1 << (i % 64);
    }

    fn contains(&self, r: RelicId) -> bool {
        let i = r.index();
        self.0[i / 64] & (1 << (i % 64)) != 0
    }
}

/// `initializeRelicList` again (J:dungeons/AbstractDungeon.java:1294-1424): the full generated
/// pools, the five `Collections.shuffle(pool, new java.util.Random(relicRng.randomLong()))` in
/// order common, uncommon, rare, shop, boss, then every key outside `current ∪ rejected ∪
/// unseen stock` removed, so each pool holds exactly the keys the history leaves possible, in an
/// order the game's own mechanism produces. The unseen stock (a shop whose screen never
/// opened) is then drawn again by `merchant::regenerate_stock`.
fn regenerate_relic_pools(g: &mut Game) {
    let mut keep = KeySet::new();
    let p = &g.relic_pools;
    for pool in [&p.common, &p.uncommon, &p.rare, &p.shop, &p.boss] {
        for &r in pool {
            keep.insert(r);
        }
    }
    for &r in &g.det.rejected {
        keep.insert(r);
    }
    // A reward relic drawn before its screen (a combat event's pre-added reward,
    // `RewardItem::hidden`): from the player's point of view still in its pool, as an unseen shop
    // stock's; [`redraw_hidden_reward_relics`] draws it again from the regenerated pool.
    for it in &g.room.rewards {
        if let (Some(HiddenDraw::Relic { .. }), Some(r)) = (it.hidden, &it.relic)
            && r.id.def().library != RelicLibrary::None
        {
            keep.insert(r.id);
        }
    }
    if g.room.class == RoomClass::ShopRoom
        && g.room
            .shop
            .is_some_and(|sh| sh.merchant.is_some() && !sh.screen_opened)
    {
        for sr in &g.ui.shop_screen.relics {
            if sr.relic.id.def().library != RelicLibrary::None {
                keep.insert(sr.relic.id);
            }
        }
    }
    let site = site!("AbstractDungeon#initializeRelicList");
    // The class's tier lists, as `abstract_dungeon::initialize_relic_list` reads them
    // (`populateRelicPool(pool, tier, player.chosenClass)`).
    let class = g.player.class.pools();
    for (tier, unshuffled) in [
        (RelicTier::Common, class.common_relic_pool_unshuffled),
        (RelicTier::Uncommon, class.uncommon_relic_pool_unshuffled),
        (RelicTier::Rare, class.rare_relic_pool_unshuffled),
        (RelicTier::Shop, class.shop_relic_pool_unshuffled),
        (RelicTier::Boss, class.boss_relic_pool_unshuffled),
    ] {
        let seed = rng!(g, RelicRng.random_long(), site);
        let pool = g.relic_pools.pool_mut(tier);
        pool.clear();
        pool.extend_from_slice(unshuffled);
        java_shuffle(pool, &mut JavaUtilRandom::new(seed));
        pool.retain(|&r| keep.contains(r));
    }
}

/// The reward relics a combat event drew before its fight (`RewardItem::hidden`: Dead
/// Adventurer's, Colosseum's, Mind Bloom's, Mysterious Sphere's), hidden until the reward screen,
/// drawn again in the rewards' order as the game drew them: the tier by `returnRandomRelicTier()`
/// when it was rolled, then the relic by the same `returnRandom*Relic` from the regenerated
/// pools (which [`regenerate_relic_pools`] gave the old key back), so a determinized fight's
/// reward relic is a draw of the possible ones, never the true one.
fn redraw_hidden_reward_relics(g: &mut Game) {
    for i in 0..g.room.rewards.len() {
        let Some(HiddenDraw::Relic {
            tier,
            tier_rolled,
            kind,
        }) = g.room.rewards[i].hidden
        else {
            continue;
        };
        let tier = if tier_rolled {
            abstract_dungeon::return_random_relic_tier(g)
        } else {
            tier
        };
        let r = match kind {
            RelicDraw::Plain => abstract_dungeon::return_random_relic(g, tier),
            RelicDraw::Screenless => abstract_dungeon::return_random_screenless_relic(g, tier),
            RelicDraw::NonCampfire => abstract_dungeon::return_random_non_campfire_relic(g, tier),
        };
        let it = &mut g.room.rewards[i];
        it.relic = Some(r);
        it.hidden = Some(HiddenDraw::Relic {
            tier,
            tier_rolled,
            kind,
        });
    }
}

/// The gold a combat event rolled before its fight (`RewardItem::hidden`: `miscRng.random(lo,
/// hi)`, Dead Adventurer's, Mushrooms', Masked Bandits', Mysterious Sphere's), hidden until the
/// reward screen, rolled again on the determinized `miscRng`; the item's fixed part kept, Golden
/// Idol's bonus recomputed (`incrementGold`).
fn redraw_hidden_reward_gold(g: &mut Game) {
    let idol = crate::rewards::reward_item::gold_bonus_applies(g);
    for i in 0..g.room.rewards.len() {
        let Some(HiddenDraw::Gold { rolled, lo, hi }) = g.room.rewards[i].hidden else {
            continue;
        };
        let new = rng!(
            g,
            MiscRng.random_range(lo, hi),
            site!("AbstractRoom#addGoldToRewards")
        );
        let it = &mut g.room.rewards[i];
        it.increment_gold(idol, new.wrapping_sub(rolled));
        it.hidden = Some(HiddenDraw::Gold {
            rolled: new,
            lo,
            hi,
        });
    }
}

// ---------------------------------------------------------------------------------------------
// The validator (design §2.5 T4a).

/// The generation invariants a determinized (or any) run state must satisfy, as a list of
/// violations (empty when valid): the encounter lists' lengths against their records and the
/// act's rules ([`dungeon_act`]: the right pool per generation index, no repeat of the previous
/// entry, none of the one before it for `monsterList`, the first strong entry outside the last
/// weak one's exclusions and under no other rule (`populateFirstStrongEnemy`: TheBeyond's 3
/// Darklings, weak and strong, may sit two after itself), elites from the elite pool with no
/// repeat), each list's live head equal to the last entry handed out; in Acts 2-3 `bossList`
/// against its record (the act's bosses, a boss start's, each once, the public head, the length
/// the removals leave); in Act 4 TheEnding's fixed lists and boss list less what the rooms
/// popped and removed ([`validate_ending_lists`]); the five relic pools made of their tier's
/// keys without duplicates, none of `relicsToRemoveOnStart`, every key allowed by the mask; O9's
/// pool rules under a mask
/// (`ContentMask::pool_problems`); a closed chest's pre-roll inside its size's table; a combat
/// event's pre-drawn reward relic out of every pool and allowed, its gold roll in range; every
/// stream equal to `new Random(seed[+floor], counter)` (`loadSeeds`' reconstruction: the `?`
/// roll's and the event pick's duplicates are exact); under Runic Dome, every move of an audited
/// class that is still to execute an outcome of the player's belief about it, the history's last
/// entry that move's ([`validate_dome`]); every waiting autoplay's hidden target one of the
/// monsters it was rolled over ([`waiting_targets`]).
pub fn validate(g: &Game) -> Vec<String> {
    let mut v = Vec::new();
    let act = dungeon_act(g);
    if !(1..=4).contains(&act) {
        v.push(format!("act {act}: no dungeon to validate"));
        return v;
    }
    if act == 4 {
        validate_ending_lists(g, &mut v);
    } else {
        validate_rolled_lists(g, act, &mut v);
    }
    validate_run(g, &mut v);
    validate_dome(g, &mut v);
    validate_rolls(g, &mut v);
    for (t, m) in waiting_targets(g) {
        if !m.is_some_and(|m| t.pool().contains(&m)) {
            v.push(format!(
                "a waiting autoplay's target {m:?} is outside {t:?}"
            ));
        }
    }
    v
}

/// A base damage rolled at construction ([`validate`]) is one amount of its range everywhere
/// the game holds it ([`set_rolled`]'s list): the class's field, the `damage` entry's base, the
/// held move of that attack, the intent's copies when they are that attack's (its base, for a
/// monster neither dying nor dead; and for a held attack whose intent is on screen the number
/// the amount displays), the outcomes of a belief about the monster.
fn validate_rolls(g: &Game, v: &mut Vec<String>) {
    for mo in g.mons.list.iter().chain(&g.mons.pending) {
        let Some(r) = monsters::rolled_damage(g, mo.id) else {
            continue;
        };
        let mut ai = mo.ai.clone();
        let Some(&mut held) = monsters::rolled_field(&mut ai) else {
            v.push(format!("{:?}: a roll and no field for it", mo.id));
            continue;
        };
        let who = format!("{:?} (monster {})", mo.id, mo.r.0);
        if !(r.lo..=r.hi).contains(&held) {
            v.push(format!("{who}: rolled {held} outside {}..={}", r.lo, r.hi));
        }
        if mo.damage[r.slot].base != held {
            v.push(format!(
                "{who}: rolled {held}, damage[{}].base {}",
                r.slot, mo.damage[r.slot].base
            ));
        }
        if let Some(mv) = mo.move_
            && mv.next_move == r.mv
            && mv.base_damage != held
        {
            v.push(format!(
                "{who}: rolled {held}, the held move {}",
                mv.base_damage
            ));
        }
        // (A dying or dead monster's intent fields are no state: the canonical dump masks
        // them, and a game read from one holds the constructor's values there.)
        if !mo.c.is_dying && !mo.c.is_dead && mo.next_move == r.mv && mo.intent_base_dmg != held {
            v.push(format!(
                "{who}: rolled {held}, the intent's base {}",
                mo.intent_base_dmg
            ));
        }
        if abstract_monster::rolled_on_screen(g, mo, r)
            && mo.intent_dmg != abstract_monster::displayed_damage(g, mo.r, held)
        {
            v.push(format!(
                "{who}: rolled {held}, which displays {}; the intent's number is {}",
                abstract_monster::displayed_damage(g, mo.r, held),
                mo.intent_dmg
            ));
        }
        for b in g.mons.beliefs.iter().filter(|b| b.m == mo.r) {
            for o in b.dist.iter() {
                let mut ai = o.ai.clone();
                let of = monsters::rolled_field(&mut ai).map(|f| *f);
                if of != Some(held) || (o.mv.next_move == r.mv && o.mv.base_damage != held) {
                    v.push(format!(
                        "{who}: rolled {held}, an outcome of its belief {of:?} / {}",
                        o.mv.base_damage
                    ));
                }
            }
        }
    }
}

/// Under Runic Dome ([`validate`]): a move set and not yet executed, of a monster whose class is
/// audited, is an outcome of the player's belief about it (a world's sampled move as much as a
/// real game's rolled one), and the history's last entry is that move's byte (`setMove` pushes
/// it; [`move_dist::as_if`] replaces it).
fn validate_dome(g: &Game, v: &mut Vec<String>) {
    if !g.mons.hidden || !move_dist::hides_intents(g) {
        return;
    }
    for b in &g.mons.beliefs {
        if b.executed || b.dist.is_empty() || b.dist.inexact {
            continue;
        }
        let Some(mo) = monster(g, b.m) else {
            continue;
        };
        let Some(mv) = mo.move_ else {
            continue;
        };
        if !monsters::move_dist_audited(mo.id) {
            continue;
        }
        if !b.dist.find(&mv).is_some_and(|o| o.p > 0.0) {
            v.push(format!(
                "{}'s move {mv:?} is outside the player's belief about it",
                mo.id.java_id()
            ));
        }
        if mv.next_move != -1 && mo.move_history.last() != Some(&mv.next_move) {
            v.push(format!(
                "{}'s history ends with {:?}, not its set move {}",
                mo.id.java_id(),
                mo.move_history.last(),
                mv.next_move
            ));
        }
    }
}

/// TheEnding's lists against their records (Act 4; [`regenerate_ending_lists`]): `monsterList`
/// and `eliteMonsterList` its three "Shield and Spear" less the entries handed out (but a live
/// head) and popped unseen, nothing generated; `bossList` its three "The Heart" less the boss
/// room's removal, `bossKey` the Heart.
fn validate_ending_lists(g: &Game, v: &mut Vec<String>) {
    use EncounterId::{ShieldAndSpear, TheHeart};
    for (name, l, rec) in [
        ("monsterList", &g.monster_list, &g.det.monster),
        ("eliteMonsterList", &g.elite_monster_list, &g.det.elite),
    ] {
        if rec.generated != 0 {
            v.push(format!(
                "{name}: {} entries generated in TheEnding, whose lists are fixed",
                rec.generated
            ));
        }
        let popped =
            ((rec.taken + rec.unseen) as usize).saturating_sub(rec.generated_head_live() as usize);
        let want = ENDING_LIST_LEN.saturating_sub(popped) + rec.forced.is_some() as usize;
        if popped > ENDING_LIST_LEN || l.len() != want {
            v.push(format!(
                "{name} has {} entries, TheEnding's {want} after {popped} popped",
                l.len()
            ));
        }
        for (i, &e) in l.iter().enumerate() {
            let ok = if i == 0 && rec.forced.is_some() {
                rec.forced == Some(e)
            } else {
                e == ShieldAndSpear
            };
            if !ok {
                v.push(format!("{name}[{i}] = {e:?} is not TheEnding's"));
            }
        }
    }
    let rec = &g.det.boss;
    let removed = rec.removed.iter().flatten().count();
    if let Some(e) = rec.removed.iter().flatten().find(|&&e| e != TheHeart) {
        v.push(format!("a boss room in TheEnding removed {e:?}"));
    }
    if g.boss_list.len() + removed != ENDING_LIST_LEN || g.boss_list.iter().any(|&e| e != TheHeart)
    {
        v.push(format!(
            "bossList {:?} is not TheEnding's three Hearts less {removed} removed",
            g.boss_list
        ));
    }
    if g.boss_key != Some(TheHeart) {
        v.push(format!("bossKey {:?} is not the Heart", g.boss_key));
    }
}

/// The length of each of TheEnding's three lists (J:dungeons/TheEnding.java:161-171, 190-195;
/// `the_ending::generate_monsters`, `the_ending::initialize_boss`).
const ENDING_LIST_LEN: usize = 3;

/// The rolled lists of Acts 1-3 against their records and the act's rules ([`validate`]).
fn validate_rolled_lists(g: &Game, act: i32, v: &mut Vec<String>) {
    let lists = ActMonsterLists::get(act);
    let mask = g.content_mask.as_ref();
    let in_pool = |p: &[Weighted], e: EncounterId| p.iter().any(|w| w.encounter == e);
    // monsterList
    {
        let rec = &g.det.monster;
        let l = &g.monster_list;
        if l.len() != rec.expected_len() {
            v.push(format!(
                "monsterList has {} entries, the record implies {}",
                l.len(),
                rec.expected_len()
            ));
        }
        let head_want = if rec.forced.is_some() {
            rec.forced
        } else if rec.head_live {
            rec.recent[1]
        } else {
            None
        };
        if rec.head_public() && l.first() != head_want.as_ref() {
            v.push(format!(
                "monsterList's head {:?} is not the public head {:?}",
                l.first(),
                head_want
            ));
        }
        // The generated entries in the list (a forced head is not one), their generation
        // indices, and the entries before them as the rules saw them: the seen generated
        // entries (`recent`; a generated live head is both the last of them and the list's
        // first generated entry), then the entries popped unseen (unknown: a rule whose
        // predecessor is one is not checked), then the list.
        let made: &[EncounterId] = if rec.forced.is_some() && !l.is_empty() {
            &l[1..]
        } else {
            l
        };
        let live = rec.generated_head_live() as u32;
        let base = rec.taken + rec.unseen - live;
        let seen: &[Option<EncounterId>] = if live == 1 {
            &rec.recent[..1]
        } else {
            &rec.recent
        };
        let chain: Vec<Option<EncounterId>> = seen
            .iter()
            .copied()
            .chain(std::iter::repeat_n(None, rec.unseen as usize))
            .chain(made.iter().map(|&e| Some(e)))
            .collect();
        let off = chain.len() - made.len();
        let before = |j: usize, back: usize| -> Option<EncounterId> {
            (off + j).checked_sub(back).and_then(|k| chain[k])
        };
        for (j, &e) in made.iter().enumerate() {
            let i = j + rec.forced.is_some() as usize;
            let idx = base + j as u32;
            let slot = hallway_slot(lists.weak_count as u32, idx);
            let ok = match slot {
                Some(HallwaySlot::Weak) => in_pool(lists.weak, e),
                Some(HallwaySlot::FirstStrong | HallwaySlot::Strong) => in_pool(lists.strong, e),
                None => false,
            };
            if !ok {
                v.push(format!(
                    "monsterList[{i}] = {e:?} is not of its slot's pool (index {idx})"
                ));
            }
            if slot == Some(HallwaySlot::FirstStrong)
                && let Some(prev) = before(j, 1)
                && content::act_exclusions(act, prev).contains(&e)
            {
                v.push(format!(
                    "monsterList[{i}] = {e:?} is excluded after {prev:?}"
                ));
            }
            if mask.is_some_and(|m| !m.encounter(e)) {
                v.push(format!("monsterList[{i}] = {e:?} is masked off"));
            }
            // `populateFirstStrongEnemy` applies only the exclusions.
            if slot != Some(HallwaySlot::FirstStrong) {
                if before(j, 1) == Some(e) {
                    v.push(format!(
                        "monsterList[{i}] = {e:?} repeats the entry before it"
                    ));
                }
                if before(j, 2) == Some(e) {
                    v.push(format!(
                        "monsterList[{i}] = {e:?} repeats the entry two back"
                    ));
                }
            }
        }
        if let Some(f) = rec.forced
            && mask.is_some_and(|m| !m.encounter(f))
        {
            v.push(format!("monsterList's forced head {f:?} is masked off"));
        }
    }
    // eliteMonsterList
    {
        let rec = &g.det.elite;
        let l = &g.elite_monster_list;
        if l.len() != rec.expected_len() {
            v.push(format!(
                "eliteMonsterList has {} entries, the record implies {}",
                l.len(),
                rec.expected_len()
            ));
        }
        let head_want = if rec.forced.is_some() {
            rec.forced
        } else if rec.head_live {
            rec.recent[1]
        } else {
            None
        };
        if rec.head_public() && l.first() != head_want.as_ref() {
            v.push(format!(
                "eliteMonsterList's head {:?} is not the public head {:?}",
                l.first(),
                head_want
            ));
        }
        let made: &[EncounterId] = if rec.forced.is_some() && !l.is_empty() {
            &l[1..]
        } else {
            l
        };
        for (j, &e) in made.iter().enumerate() {
            let i = j + rec.forced.is_some() as usize;
            if !in_pool(lists.elites, e) {
                v.push(format!("eliteMonsterList[{i}] = {e:?} is not an elite"));
            }
            if mask.is_some_and(|m| !m.encounter(e)) {
                v.push(format!("eliteMonsterList[{i}] = {e:?} is masked off"));
            }
            let prev = if j > 0 {
                Some(made[j - 1])
            } else if rec.unseen > 0 {
                None // an entry popped unseen sits before the first one: unknown
            } else if rec.generated_head_live() {
                rec.recent[0]
            } else {
                rec.recent[1]
            };
            if prev == Some(e) {
                v.push(format!(
                    "eliteMonsterList[{i}] = {e:?} repeats the entry before it"
                ));
            }
        }
    }
    // bossList (Acts 2-3; Act 1's tail is dead state, rebuilt without its record).
    if act >= 2 {
        let rec = &g.det.boss;
        let l = &g.boss_list;
        let own = |e: EncounterId| lists.bosses.contains(&e) || rec.forced == Some(e);
        for (i, &e) in l.iter().enumerate() {
            if !own(e) {
                v.push(format!(
                    "bossList[{i}] = {e:?} is not one of the act's bosses"
                ));
            }
            if l[..i].contains(&e) {
                v.push(format!("bossList holds {e:?} twice"));
            }
            if rec.removed.contains(&Some(e)) {
                v.push(format!("bossList still holds {e:?}, whose room removed it"));
            }
            if mask.is_some_and(|m| !m.encounter(e)) && rec.forced != Some(e) {
                v.push(format!("bossList[{i}] = {e:?} is masked off"));
            }
        }
        let allowed = lists
            .bosses
            .iter()
            .filter(|&&b| mask.is_none_or(|m| m.encounter(b)))
            .count();
        let forced_extra = rec
            .forced
            .is_some_and(|f| !lists.bosses.contains(&f) || mask.is_some_and(|m| !m.encounter(f)));
        let want = allowed + forced_extra as usize - rec.removed.iter().flatten().count();
        if l.len() != want {
            v.push(format!(
                "bossList has {} entries, the record implies {want}",
                l.len()
            ));
        }
        if rec.removed[0].is_none() {
            let head = rec.forced.or(g.boss_key);
            if l.first() != head.as_ref() {
                v.push(format!(
                    "bossList's head {:?} is not the act's boss {head:?}",
                    l.first()
                ));
            }
        }
    }
}

/// The run's invariants of every act ([`validate`]): the relic pools, a closed chest's pre-roll,
/// a combat event's pre-drawn rewards, every stream's `(seed, counter)` reconstruction.
fn validate_run(g: &Game, v: &mut Vec<String>) {
    let mask = g.content_mask.as_ref();
    // The relic pools.
    {
        let p = &g.relic_pools;
        for (name, tier, pool) in [
            ("common", RelicTier::Common, &p.common),
            ("uncommon", RelicTier::Uncommon, &p.uncommon),
            ("rare", RelicTier::Rare, &p.rare),
            ("shop", RelicTier::Shop, &p.shop),
            ("boss", RelicTier::Boss, &p.boss),
        ] {
            for (i, &r) in pool.iter().enumerate() {
                if r.def().tier != tier {
                    v.push(format!(
                        "{name} pool holds {r:?} of tier {:?}",
                        r.def().tier
                    ));
                }
                if pool[..i].contains(&r) {
                    v.push(format!("{name} pool holds {r:?} twice"));
                }
                if g.relics_to_remove_on_start.contains(&r) {
                    v.push(format!("{name} pool holds {r:?}, removed at the start"));
                }
                if mask.is_some_and(|m| !m.relic(r)) {
                    v.push(format!("{name} pool holds {r:?}, masked off"));
                }
            }
        }
        if let Some(m) = mask {
            for p in m.pool_problems_for(g.player.class) {
                v.push(format!("mask: {p}"));
            }
        }
    }
    // A closed chest's pre-roll: the one `random(0, 99)` roll sets gold and tier together
    // (J:rewards/chests/AbstractChest.java:43-55): small 75/25/0 with gold below 50 (gold ⇒
    // COMMON), medium 35/50/15 with gold below 35 (gold ⇔ COMMON, J:rewards/chests/
    // MediumChest.java:13-18), large 0/75/25 with gold below 50 (gold ⇒ UNCOMMON).
    if let Some(c) = &g.room.chest
        && !c.is_open
        && c.kind != ChestKind::Boss
    {
        let ok = matches!(
            (c.kind, c.gold_reward, c.relic_reward),
            (ChestKind::Small, true, Some(RelicReward::CommonRelic))
                | (
                    ChestKind::Small,
                    false,
                    Some(RelicReward::CommonRelic | RelicReward::UncommonRelic)
                )
                | (ChestKind::Medium, true, Some(RelicReward::CommonRelic))
                | (
                    ChestKind::Medium,
                    false,
                    Some(RelicReward::UncommonRelic | RelicReward::RareRelic)
                )
                | (ChestKind::Large, true, Some(RelicReward::UncommonRelic))
                | (
                    ChestKind::Large,
                    false,
                    Some(RelicReward::UncommonRelic | RelicReward::RareRelic)
                )
        );
        if !ok {
            v.push(format!(
                "a closed {:?} chest with gold {} and tier {:?}: outside its table",
                c.kind, c.gold_reward, c.relic_reward
            ));
        }
    }
    // A combat event's pre-drawn rewards (`RewardItem::hidden`): a relic popped from its pool
    // (in none of them now) and allowed by the mask, a gold roll inside its range.
    for it in &g.room.rewards {
        match (it.hidden, &it.relic) {
            (Some(HiddenDraw::Relic { .. }), Some(r))
                if r.id.def().library != RelicLibrary::None =>
            {
                let p = &g.relic_pools;
                if [&p.common, &p.uncommon, &p.rare, &p.shop, &p.boss]
                    .iter()
                    .any(|pool| pool.contains(&r.id))
                {
                    v.push(format!(
                        "the hidden reward relic {:?} is still in a pool",
                        r.id
                    ));
                }
                if mask.is_some_and(|m| !m.relic(r.id)) {
                    v.push(format!("the hidden reward relic {:?} is masked off", r.id));
                }
            }
            (Some(HiddenDraw::Gold { rolled, lo, hi }), _) if !(lo..=hi).contains(&rolled) => {
                v.push(format!(
                    "the hidden gold roll {rolled} is outside {lo}..={hi}"
                ));
            }
            _ => {}
        }
    }
    // Every stream is `new Random(seed[+floor], counter)`.
    let floor_seed = g.seed.wrapping_add(g.floor_num as i64);
    for st in Stream::ALL {
        if st == Stream::MapRng {
            continue;
        }
        let r = g.rng.get(st);
        let base = crate::rng::fix::base(g.seed, st, g.floor_num);
        if *r != StsRandom::with_counter(base, r.counter) {
            v.push(format!(
                "{} is not new Random(seed, {}): the (seed, counter) reconstruction fails",
                st.java_name(),
                r.counter
            ));
        }
    }
    let c = g.rng.logic_unseeded;
    if c != StsRandom::with_counter(floor_seed ^ 0x5EED_C0DE, c.counter) {
        v.push("the courier stream is not (seed + floor) ^ 0x5EED_C0DE at its counter".into());
    }
    if let Some(n) = g.rng.neow
        && n != StsRandom::with_counter(crate::rng::fix::neow_base(g.seed), n.counter)
    {
        v.push("neowRng is not new Random(seed) at its counter".into());
    }
}
