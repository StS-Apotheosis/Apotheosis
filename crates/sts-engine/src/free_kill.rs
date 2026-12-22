//! Java: (none) — the free-kill detector (notes/design.md "The free-kill rule (the user's spec,
//! 2026-10-07; …)"; the audit behind it, docs/research/2026-10-07-free-kill-audit.md). **Not Java
//! state:** game logic never reads [`Guard`]; it is never dumped, compared or exported, and it is
//! off in every game but the detector's own clones, so the determinism set does not move.
//!
//! **The free-kill set** at a COMBAT_TURN decision: the legal card plays (card and target) that,
//! played from the real state and settled to the **win point**, win the combat with nothing that
//! outlives it changed and no hidden information read on the way. Per play ([`play_verdict`]):
//! - the state is cloned into a scratch game, the guard switched on, the play applied and the
//!   clone settled ([`settle::run_until_decision`]);
//! - **the win point** is the entry of `endBattle` (`rooms::abstract_room::end_battle`), which
//!   R-DEATH reaches only at a release point, so the play's action queue has settled: HP lost after
//!   the killing blow counts (Sharp Hide's and Spiker's thorns, Pain in hand, J:powers/
//!   SharpHidePower.java:34-41, ThornsPower.java:40-47, J:cards/curses/Pain.java:34-35), and
//!   `onVictory`'s flat heals and the rewards do not (Burning Blood's heal is not part of the play;
//!   J:rooms/AbstractRoom.java:451-498). "Won" is `endBattle` reached with the player alive and
//!   not escaping: Awakened One's first death, a Darkling dying alone or a Slime Boss split leave
//!   the combat going, a leader's death ends it with its minions (each `die()`'s own code);
//! - the play is in the set when the clone won, the guard saw no hidden read before the kill
//!   ([`HiddenRead`]), the run state ([`RunState`]: HP, max HP, gold, the master deck, the potions
//!   and the relic counters that outlive the combat) at the win point equals the decision's, and
//!   the card is not Havoc (excluded outright, Frozen Eye or not).
//!
//! **The hidden-read guard** ([`Guard`], `Game::fk`), at the engine's choke points:
//! - every draw on a generator: the `draw.rs` functions behind `rng!` (the 13 streams but `aiRng`,
//!   `neowRng`, the labelled local generators and R-COURIER's), when the call has more than one
//!   possible outcome (`random(0)` and `random(k, k)` have one: a random target among one candidate is not
//!   a read). Shuffles draw their seed there (`CardGroup.shuffle`'s `shuffleRng.randomLong()`), so
//!   every shuffle is a read, as are random spots and random targets among two or more;
//! - every card that leaves the top of the draw pile (`AbstractPlayer.draw`, Havoc's and Mayhem's
//!   PlayTopCardAction) while its position is not public: the tracker (`crate::know`) does not
//!   know offset 0, Frozen Eye (which the determinizer leaves alone) is not held, and at least two
//!   cards sit at unknown positions (with one, the top's identity follows from the pile's public
//!   contents).
//!
//!   A card taken out of the draw pile by identity (Secret Weapon's and Secret Technique's picks)
//!   reads no order. The guard is off in every real game: one predictable branch per draw.
//! - under Runic Dome, every read of a monster's current move while the player's belief about it
//!   has more than one outcome ([`HiddenRead::MonsterMove`]; the determinizer samples such a
//!   move per world, `crate::determinize`), or while the game holds no belief about it (a
//!   state read in the middle of a fight): noted where the world signature marks the read
//!   (`crate::world::mark_move_read`: a monster's turn, the cards that read the target's intent,
//!   the Shield Gremlin's block, a large slime's split trigger and Darkling's `damage`). The one
//!   read that is not noted is a roll's own (Writhing Mass's Reactive reads `lastMove` of the
//!   move it replaces): it re-picks the intent alone, as the `aiRng` draw beside it (next
//!   paragraph), and that draw sets [`Guard::ai_before_kill`].
//! - the hit of an attack whose base damage the monster rolled at construction and the player
//!   has not seen ([`HiddenRead::RolledDamage`]: a Louse's bite, a Darkling's Nip; the
//!   determinizer draws such an amount again per world): noted where the monster's turn
//!   executes the attack (`crate::world::mark_roll_hit`). The number such an intent puts on
//!   screen is no read here (the intent alone, as a re-picked move).
//!
//! **`aiRng` is not a hidden read** (the user, 2026-10-07): a monster's move re-pick mid-play
//! (Writhing Mass's Reactive re-rolls its intent on every hit) changes its intent alone, never HP
//! or block, so it cannot decide whether the play kills; counting it dropped every multi-hit
//! attack that finishes a Writhing Mass. Gotcha: this rests on no `aiRng` draw changing damage,
//! block or HP before the kill, which a future port could break silently; `sts-freekill-leak`
//! reruns every play that drew `aiRng` before its kill with the clone's `aiRng` reseeded
//! ([`Guard::ai_before_kill`], [`Detector::ai_reads`]), and its membership must not change.
//!
//! **Before the kill, not the win point** (the user, 2026-10-07). A read counts while some
//! monster is neither dying nor escaping (`areMonstersBasicallyDead` false); once every monster
//! is, the reads before the win point are recorded apart ([`Guard::post_kill`]): nothing after the
//! kill can un-win the combat. Few actions run after the kill at all: the killing DamageAction
//! runs `clearPostCombatActions`, which keeps only Heal, GainBlock, UseCard and Damage-type
//! actions (`game_action_manager::clear_post_combat_actions`), so Wild Strike's Wound, Reckless
//! Charge's Dazed and Pommel Strike's draw never run. The real post-kill reads today are Strange
//! Spoon's roll in UseCardAction on an exhausting attack that killed, and a draw queued before a
//! leader's minions die (Pommel Strike killing Reptomancer). Strange Spoon has no rule of its own:
//! its roll excludes a play only when it comes before the kill and decides it (Seeing Red under
//! Charon's Ashes). **Future-proofing:** a post-kill read is allowed only while nothing in the
//! run state ([`RunState`], the set's own comparison) changes between the kill point and the win
//! point ([`Guard::kill`], taken where the last monster starts dying or fleeing,
//! `abstract_monster::die` and `escape`, or else at the first post-kill read); otherwise the play
//! is out ([`post_kill_verdict`]). **What it catches, exactly:** a change after the kill that comes
//! back to the decision's value (a change that stays is already the set's own `RunState::diff`,
//! [`Verdict::Changed`]). A post-kill random read that decides *whether* a change happens is
//! invisible to one clone, which shows Changed or Free for its own draw: only the leak test
//! (`sts-freekill-leak`, over determinized copies) can catch that, so porting content with random
//! effects after a kill, or with hidden reads during one, means re-running it (docs/PORTING.md).
//! Known misses (the spec allows them): random
//! effects before the damage, as Fiend Fire's and unupgraded True Grit's random exhausts
//! (FK-AUDIT §4.2).
//!
//! **Rule off** ([`rule_off`]): the spec's conditions, any of which empties the set (the raw set
//! is still computed for tools). **END TURN's exemption** ([`end_turn_exempt`]): END TURN itself
//! wins at the turn's end. Both read public state only.

use crate::Game;
use crate::characters::abstract_player::has_relic;
use crate::creature::Creature;
use crate::game::{Outcome, Stop};
use crate::generated::enums::CardTags;
use crate::generated::ids::{CardId, MonsterId, OrbId, PowerId, RelicId};
use crate::input::{self, Input};
use crate::monsters::Monster;
use crate::monsters::MonsterAi;
use crate::monsters::monster_group;
use crate::powers::PowerData;
use crate::settle::{self, Decision, DecisionKind};

/// What the guard saw first ([`Guard::read`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenRead {
    /// A draw with more than one possible outcome, on the stream (its Java field name) or local
    /// generator (its trace label) named.
    Rng(&'static str),
    /// A card left the top of the draw pile from a position the player had not seen (a draw, or
    /// PlayTopCardAction).
    DrawTop,
    /// Under Runic Dome, a monster's current move was read while the player could not tell it:
    /// an open belief, or none recorded (`crate::world::mark_move_read`).
    MonsterMove,
    /// A monster executed the attack whose base damage it rolled at construction while the
    /// player had not seen the amount (`crate::world::mark_roll_hit`).
    RolledDamage,
}

/// The hidden-read guard of one game (module docs). Off (`Default`) in every real game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Guard {
    /// Recording: on in the detector's clones only, from the play's input to the win point.
    pub on: bool,
    /// The first hidden read before the kill (some monster neither dying nor escaping).
    pub read: Option<HiddenRead>,
    /// The first hidden read after the kill, before the win point (allowed; module docs).
    pub post_kill: Option<HiddenRead>,
    /// An `aiRng` draw happened before the kill (allowed: a monster's move re-pick changes only
    /// its intent; the leak test reruns such plays with `aiRng` reseeded).
    pub ai_before_kill: bool,
    /// The run state at the kill point (every monster dying or escaping; [`note_kill`], or the
    /// first post-kill read when no death marked it), for [`post_kill_verdict`].
    pub kill: Option<RunState>,
    /// The run state at the win point, once the clone reached it (which switches recording off).
    pub win: Option<RunState>,
}

/// The stream whose draws are not hidden reads (the user, 2026-10-07; module docs).
pub const AI_RNG: &str = crate::rng::Stream::AiRng.java_name();

/// A hidden read while `g.fk.on` (module docs): before the kill it excludes the play, after it
/// it is recorded apart; an `aiRng` draw before the kill is recorded apart too
/// ([`Guard::ai_before_kill`]) and excludes nothing.
pub fn note_read(g: &mut Game, r: HiddenRead) {
    let after = monster_group::are_monsters_basically_dead(g);
    if r == HiddenRead::Rng(AI_RNG) && !after {
        g.fk.ai_before_kill = true;
        return;
    }
    if after && g.fk.kill.is_none() {
        g.fk.kill = Some(RunState::of(g)); // the kill point no death marked (module docs)
    }
    let slot = if after {
        &mut g.fk.post_kill
    } else {
        &mut g.fk.read
    };
    if slot.is_none() {
        *slot = Some(r);
    }
}

/// The last monster started dying (`abstract_monster::die`, once every monster is dying or
/// escaping): the kill point's run state, while `g.fk.on`.
pub fn note_kill(g: &mut Game) {
    if g.fk.kill.is_none() {
        g.fk.kill = Some(RunState::of(g));
    }
}

/// The future-proofing condition on a won play (module docs): a hidden read after the kill makes
/// the play out (that read, as a [`Verdict::Hidden`]) when the run state changed between the kill
/// point (`kill`) and the win point (`win`); otherwise `None`.
pub fn post_kill_verdict(
    post_kill: Option<HiddenRead>,
    kill: Option<RunState>,
    win: &RunState,
) -> Option<Verdict> {
    let r = post_kill?;
    match kill {
        Some(k) if k.diff(win).is_none() => None,
        _ => Some(Verdict::Hidden(r)),
    }
}

/// A card is about to leave the top of the draw pile (`AbstractPlayer.draw`, PlayTopCardAction):
/// a read unless its position is public (module docs). Call only while `g.fk.on`.
pub fn note_top_card(g: &mut Game) {
    let k = &g.know.draw;
    let known = k.entries().first().is_some_and(|&(_, pos)| pos == 0)
        || g.player.draw.len() <= k.entries().len() + 1
        || has_relic(g, RelicId::FrozenEye);
    if !known {
        note_read(g, HiddenRead::DrawTop);
    }
}

/// `endBattle` was entered (its first line; module docs): the win point of a clone that is
/// recording, unless the player is dead or escaping. The run state is taken and recording stops;
/// the clone is ended there (`outcome`), since nothing after the win point matters to it.
pub fn note_end_battle(g: &mut Game) {
    if g.player.c.is_escaping || g.player.c.is_dead || g.player.c.hp <= 0 {
        return;
    }
    g.fk.win = Some(RunState::of(g));
    g.fk.on = false;
    if g.outcome.is_none() {
        g.outcome = Some(Outcome::CombatWon);
    }
}

/// The relics whose counter a combat's end resets whatever it was (each class's `onVictory` sets
/// it to −1: J:relics/Kunai.java:43-44, Shuriken.java:43-44, OrnamentalFan.java:41-42,
/// LetterOpener.java:47-48, Pocketwatch.java:49-50, VelvetChoker.java:75-76, HornCleat.java:41-43,
/// CaptainsWheel.java:41-43, StoneCalendar.java:56-57): their in-combat counts do not outlive it.
/// Every other relic's counter and `usedUp` are compared (a relic missing here only makes the set
/// smaller).
const COMBAT_SCOPED_RELICS: [RelicId; 9] = [
    RelicId::Kunai,
    RelicId::Shuriken,
    RelicId::OrnamentalFan,
    RelicId::LetterOpener,
    RelicId::Pocketwatch,
    RelicId::VelvetChoker,
    RelicId::HornCleat,
    RelicId::CaptainsWheel,
    RelicId::StoneCalendar,
];

/// The counter relics a combat may prime (the user, 2026-10-07 late evening): their counters
/// carry into the next combat, but advancing them is allowed, so the set does not compare them
/// and a non-killing play that advances one is exempt from the penalty ([`advances_counter`],
/// [`Detector::exempt`]). Pen Nib and Nunchaku count attacks (J:relics/PenNib.java:25-50,
/// Nunchaku.java:29-39), Ink Bottle every card (InkBottle.java:24-44), Sundial shuffles, which any
/// play's draws can cause (Sundial.java:32-40).
pub const COUNTER_RELICS: [RelicId; 4] = [
    RelicId::PenNib,
    RelicId::Nunchaku,
    RelicId::InkBottle,
    RelicId::Sundial,
];

/// Whether playing `card` advances a counter relic the player holds ([`COUNTER_RELICS`]): any
/// card under Ink Bottle or Sundial, an attack under Pen Nib or Nunchaku.
pub fn advances_counter(g: &Game, card: crate::cards::CardRef) -> bool {
    if has_relic(g, RelicId::InkBottle) || has_relic(g, RelicId::Sundial) {
        return true;
    }
    (has_relic(g, RelicId::PenNib) || has_relic(g, RelicId::Nunchaku))
        && g.cards[card].card_type() == crate::generated::enums::CardType::Attack
}

/// FNV-1a over 64-bit words.
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn word(&mut self, w: i64) {
        for b in w.to_le_bytes() {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// What a free kill must leave unchanged: the state that outlives the combat (module docs). The
/// master deck, the potions and the relics are digests (FNV-1a of each entry's fields, with the
/// lengths).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunState {
    pub hp: i32,
    pub max_hp: i32,
    pub gold: i32,
    /// Each master-deck card's id, `timesUpgraded` and `misc`.
    pub deck: u64,
    /// Each potion slot's potion (or none).
    pub potions: u64,
    /// Each relic's id, `counter` and `usedUp`, but for [`COMBAT_SCOPED_RELICS`]' and
    /// [`COUNTER_RELICS`]' counters.
    pub relics: u64,
}

/// Which part of [`RunState`] a play changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Hp,
    MaxHp,
    Gold,
    Deck,
    Potions,
    Relics,
}

impl Change {
    pub const fn name(self) -> &'static str {
        match self {
            Change::Hp => "HP",
            Change::MaxHp => "max HP",
            Change::Gold => "gold",
            Change::Deck => "deck",
            Change::Potions => "potions",
            Change::Relics => "relic counters",
        }
    }
}

impl RunState {
    pub fn of(g: &Game) -> RunState {
        let p = &g.player;
        let mut deck = Fnv::new();
        deck.word(p.master_deck.len() as i64);
        for c in &p.master_deck {
            deck.word(c.id.index() as i64);
            deck.word(c.times_upgraded as i64);
            deck.word(c.misc as i64);
        }
        let mut potions = Fnv::new();
        potions.word(p.potions.len() as i64);
        for s in &p.potions {
            potions.word(s.as_ref().map_or(-1, |q| q.id.index() as i64));
        }
        let mut relics = Fnv::new();
        relics.word(p.relics.len() as i64);
        for r in &p.relics {
            relics.word(r.id.index() as i64);
            let counter = if COMBAT_SCOPED_RELICS.contains(&r.id) || COUNTER_RELICS.contains(&r.id)
            {
                0
            } else {
                r.counter
            };
            relics.word(counter as i64);
            relics.word(r.used_up as i64);
        }
        RunState {
            hp: p.c.hp,
            max_hp: p.c.max_hp,
            gold: p.c.gold,
            deck: deck.0,
            potions: potions.0,
            relics: relics.0,
        }
    }

    /// The first part that differs from `other`, if any.
    pub fn diff(&self, other: &RunState) -> Option<Change> {
        if self.hp != other.hp {
            Some(Change::Hp)
        } else if self.max_hp != other.max_hp {
            Some(Change::MaxHp)
        } else if self.gold != other.gold {
            Some(Change::Gold)
        } else if self.deck != other.deck {
            Some(Change::Deck)
        } else if self.potions != other.potions {
            Some(Change::Potions)
        } else if self.relics != other.relics {
            Some(Change::Relics)
        } else {
            None
        }
    }
}

/// Why a play is in the set or not ([`play_verdict`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// In the set.
    Free,
    /// Havoc, never in the set.
    Havoc,
    /// The clone did not reach the win point; the decision (kind) it stopped at instead, `None`
    /// for an engine error.
    NotWon(Option<DecisionKind>),
    /// Won, but hidden information was read on the way.
    Hidden(HiddenRead),
    /// Won, but this part of the run state changed.
    Changed(Change),
    /// Not a legal play here.
    Illegal,
}

impl Verdict {
    pub fn is_free(self) -> bool {
        self == Verdict::Free
    }
}

/// Plays `input` on a clone of `g` (in `scratch`) to the win point and judges it (module docs).
/// `before` is [`RunState::of`]`(g)`.
pub fn play_verdict(g: &Game, scratch: &mut Game, input: Input, before: &RunState) -> Verdict {
    verdict_cached(g, scratch, input, &mut Some(*before))
}

// Most probes find no win. Hash the original run's deck, potions and relics
// only on the first winning play that reaches the comparison. Only the clone
// moves, so every play in a probe shares the same unmodified `g`.
fn verdict_cached(
    g: &Game,
    scratch: &mut Game,
    input: Input,
    before: &mut Option<RunState>,
) -> Verdict {
    let Input::Play { hand, .. } = input else {
        return Verdict::Illegal;
    };
    match g.player.hand.get(hand) {
        Some(&c) if g.cards[c].id == CardId::Havoc => return Verdict::Havoc,
        Some(_) => {}
        None => return Verdict::Illegal,
    }
    scratch.clone_from(g);
    // The clone ends at the win point (`note_end_battle`); `combat_end` keeps a later pass from
    // building rewards should it run on.
    scratch.cfg.stop = Stop::CombatEnd;
    scratch.fk = Guard {
        on: true,
        ..Guard::default()
    };
    if input::apply_input(scratch, input).is_err() {
        return Verdict::Illegal;
    }
    let d = settle::run_until_decision(scratch);
    let Some(win) = scratch.fk.win else {
        return Verdict::NotWon(match d {
            Decision::Error(_) => None,
            d => d.kind(),
        });
    };
    if let Some(r) = scratch.fk.read {
        return Verdict::Hidden(r);
    }
    if let Some(v) = post_kill_verdict(scratch.fk.post_kill, scratch.fk.kill, &win) {
        return v;
    }
    match before.get_or_insert_with(|| RunState::of(g)).diff(&win) {
        Some(ch) => Verdict::Changed(ch),
        None => Verdict::Free,
    }
}

/// A rule-off condition (module docs; the spec's list, in its order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleOff {
    /// A card whose kill outlives the combat in hand, draw or discard pile (or held by a
    /// monster's Stasis, whose death returns it), or in the exhaust pile while Exhume is in one of
    /// those: Feed, Hand of Greed or Ritual Dagger always; a heal card (Reaper, Bite, Bandage Up)
    /// only while its heal matters ([`heal_matters`]).
    Card(CardId),
    /// Incense Burner or Happy Flower (turn counters that carry into the next combat: only END
    /// TURN advances them), Red Skull, or Meat on the Bone while HP is above half by less than
    /// the heal it would give (the user's refinement, 2026-10-07 late evening).
    Relic(RelicId),
    /// Bird-Faced Urn held while a Power can reach the hand (the user's refinement, 2026-10-07
    /// evening; [`UrnSource`]) and a heal matters ([`heal_matters`]): each Power played heals 2
    /// (J:relics/BirdFacedUrn.java:23-29).
    Urn(UrnSource),
    /// A Writhing Mass whose Implant is unused, with this relic held (Darkstone Periapt, Du-Vu
    /// Doll, Ceramic Fish, Eternal Feather; J:monsters/beyond/WrithingMass.java:114-117).
    Implant(RelicId),
    /// Bloody Idol while a Looter or Mugger is alive (returned gold is a second reward, a second
    /// heal) and a heal matters ([`heal_matters`]).
    BloodyIdolThief,
    /// Regeneration while a heal matters ([`heal_matters`]: HP missing beyond the free end heal).
    Regeneration,
    /// Jack of All Trades, Transmutation or Foreign Influence in hand (they can generate Hand
    /// of Greed: a random colorless card of the in-combat list, or, for Foreign Influence, one
    /// of the three attacks of any colour it offers: Hand of Greed is a colorless RARE attack
    /// with no HEALING tag, `helpers::card_library::any_color_cards`). Foreign Influence is the
    /// Watcher's card and joined the list with its port (the multi-character port's S10c,
    /// 2026-11-23; notes/design.md "The free-kill rule"); an Ironclad never holds it.
    Generator(CardId),
}

impl RuleOff {
    /// A short description for tools ("Bird Faced Urn", "Feed in a pile", …).
    pub fn describe(self) -> String {
        match self {
            RuleOff::Card(c) => format!("{} in a pile", c.java_id()),
            RuleOff::Relic(r) => r.java_id().to_string(),
            RuleOff::Urn(u) => format!("Bird Faced Urn with {}", u.describe()),
            RuleOff::Implant(r) => format!("Writhing Mass's Implant pending with {}", r.java_id()),
            RuleOff::BloodyIdolThief => "Bloody Idol with a thief alive".to_string(),
            RuleOff::Regeneration => {
                "Regeneration with HP missing beyond the free end heal".to_string()
            }
            RuleOff::Generator(c) => format!("{} in hand", c.java_id()),
        }
    }
}

/// How a Power can reach the hand under Bird-Faced Urn (the spec's list, in its order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrnSource {
    /// A Power card in hand, draw or discard (or held by a monster's Stasis), or exhausted while
    /// Exhume is in one of those piles.
    PowerCard(CardId),
    /// Discovery, Alchemize (`Venomology`: a random potion, a Power Potion among them) or White
    /// Noise (a random Power) in those piles (same Exhume clause). An Ironclad never holds the
    /// Silent's and the Defect's two (the env's door), and no game holds an unported card (the
    /// content gates).
    Generator(CardId),
    /// Magnetism active (a random colorless card at each turn start; Panache, Sadistic Nature,
    /// Mayhem and Magnetism are Powers) or Creative AI active (the Defect's, ported: a random
    /// Power at each turn start, J:powers/CreativeAIPower.java).
    Power(PowerId),
    /// Dead Branch (a random card on each exhaust, J:relics/DeadBranch.java:20) or Nilry's Codex
    /// (a choice of three at each turn's end, J:actions/unique/CodexAction.java:48).
    Relic(RelicId),
    /// A Power Potion, Colorless Potion or Entropic Brew in the potion slots.
    Potion(crate::generated::ids::PotionId),
}

impl UrnSource {
    pub fn describe(self) -> String {
        match self {
            UrnSource::PowerCard(c) => format!("{} (a Power) in a pile", c.java_id()),
            UrnSource::Generator(c) => format!("{} in a pile", c.java_id()),
            UrnSource::Power(p) => format!("{} active", p.java_id()),
            UrnSource::Relic(r) => r.java_id().to_string(),
            UrnSource::Potion(p) => format!("{} in a slot", p.java_id()),
        }
    }
}

/// The spec's relics that switch the rule off by being held (Bird-Faced Urn: [`urn_source`]).
const RULE_OFF_RELICS: [RelicId; 3] = [
    RelicId::IncenseBurner,
    RelicId::HappyFlower,
    RelicId::RedSkull,
];

/// The relics that make a pending Implant worth taking.
const IMPLANT_RELICS: [RelicId; 4] = [
    RelicId::DarkstonePeriapt,
    RelicId::DuVuDoll,
    RelicId::CeramicFish,
    RelicId::EternalFeather,
];

/// Whether the monster is alive for the rule: not dead, dying, escaped or escaping.
fn alive(m: &Monster) -> bool {
    !m.c.is_dead && !m.c.is_dying && !m.escaped && !m.c.is_escaping
}

/// The heal cards (HEALING-tagged; their kill or play heals): they switch the rule off only while
/// the heal matters ([`heal_matters`]; the user, 2026-10-07 late evening). Feed, also HEALING,
/// raises max HP and always does. Self Repair (the Defect's, ported: its RepairPower heals at the
/// combat's end, J:powers/RepairPower.java:29-35): unplayed, its heal is lost only while a heal
/// matters; once played, the heal comes whatever kills, so its power switches nothing off and its
/// amount joins [`free_end_heal`]. Lesson Learned, Alchemize and Wish (HEALING-tagged in the jar
/// dump) switch the rule off always.
const HEAL_CARDS: [CardId; 4] = [
    CardId::Reaper,
    CardId::Bite,
    CardId::BandageUp,
    CardId::SelfRepair,
];

/// Whether card `id` has an effect that outlives the combat once it kills or is played (module
/// docs), given whether a heal matters now.
fn kill_effect(id: CardId, heal_matters: bool) -> bool {
    if HEAL_CARDS.contains(&id) {
        return heal_matters;
    }
    id.def().base.has_tag(CardTags::Healing)
        || matches!(id, CardId::HandOfGreed | CardId::RitualDagger)
}

/// The heal the end of the combat gives whatever the play: Burning Blood's 6 and Black Blood's 12
/// (`onVictory`, J:relics/BurningBlood.java:21-27, BlackBlood.java:20-26), and Meat on the Bone's
/// 12 when HP is already at or below half (`endBattle`'s `onTrigger`,
/// J:relics/MeatOnTheBone.java:22-29), each through Magic Flower's ×1.5, rounded, since the room
/// is still in COMBAT there (J:relics/MagicFlower.java:21-27), and an active RepairPower's amount
/// (Self Repair's: `onVictory` heals `amount` while alive, J:powers/RepairPower.java:29-35, through
/// the same Magic Flower). Heal-based conditions share it.
pub fn free_end_heal(g: &Game) -> i32 {
    let p = &g.player.c;
    let mut e = 0;
    if has_relic(g, RelicId::BurningBlood) {
        e += relic_heal(g, 6);
    }
    if has_relic(g, RelicId::BlackBlood) {
        e += relic_heal(g, 12);
    }
    if has_relic(g, RelicId::MeatOnTheBone) && meat_triggers(p.hp, p.max_hp) {
        e += relic_heal(g, 12);
    }
    // AbstractPlayer.onVictory runs the powers' onVictory after the relics'
    // (J:characters/AbstractPlayer.java:2296-2309); the sum does not depend on the order.
    for &pw in &p.powers {
        if g.powers[pw].id == PowerId::Repair {
            e += relic_heal(g, g.powers[pw].amount);
        }
    }
    e
}

/// A relic's `p.heal(n)` at the end of the combat as Magic Flower makes it: `MathUtils.round(n *
/// 1.5F)` while the room is in COMBAT, as it still is there (J:relics/MagicFlower.java:21-27).
/// Mark of the Bloom's 0 is left to the callers ([`heal_matters`], [`meat_heal`]).
fn relic_heal(g: &Game, n: i32) -> i32 {
    if has_relic(g, RelicId::MagicFlower) {
        crate::num::jround(n as f32 * 1.5) // MathUtils.round(healAmount * 1.5F)
    } else {
        n
    }
}

/// What Meat on the Bone would really heal: 12, 18 under Magic Flower, 0 under Mark of the Bloom
/// (J:relics/MarkOfTheBloom.java:16).
fn meat_heal(g: &Game) -> i32 {
    if has_relic(g, RelicId::MarkOfTheBloom) {
        0
    } else {
        relic_heal(g, 12)
    }
}

/// Whether a heal now outlives the combat: HP missing beyond [`free_end_heal`], and no Mark of the
/// Bloom (which blocks every heal, J:relics/MarkOfTheBloom.java:16).
pub fn heal_matters(g: &Game) -> bool {
    !has_relic(g, RelicId::MarkOfTheBloom) && g.player.c.max_hp - g.player.c.hp > free_end_heal(g)
}

/// Meat on the Bone's own test: `currentHealth <= maxHealth / 2.0F` (and alive).
fn meat_triggers(hp: i32, max_hp: i32) -> bool {
    hp > 0 && 2 * hp <= max_hp
}

/// Meat on the Bone switches the rule off only when losing HP to reach its threshold could pay:
/// HP above half and `ceil(HP - maxHP / 2)` under the heal it would really give ([`meat_heal`]:
/// 12, 18 under Magic Flower, 0 under Mark of the Bloom; the user, 2026-10-07 late evening, and
/// the review's correction).
fn meat_matters(g: &Game) -> bool {
    let p = &g.player.c;
    let over = 2 * p.hp - p.max_hp; // twice (HP - maxHP / 2)
    over > 0 && (over + 1) / 2 < meat_heal(g)
}

/// The smallest id of a card meeting `pred` that can reach the hand, by the spec's pile clause:
/// in hand, draw or discard; else held by a living monster's Stasis (the orb's death returns it);
/// else in the exhaust pile while Exhume is in hand, draw or discard. The smallest id, so the
/// answer is a function of the piles' public contents, not of the draw pile's hidden order.
fn reachable_card(g: &Game, pred: impl Fn(&crate::cards::Card) -> bool) -> Option<CardId> {
    let p = &g.player;
    let mut exhume_held = false;
    let mut found: Option<CardId> = None;
    for pile in [&p.hand, &p.draw, &p.discard] {
        for &c in pile.iter() {
            let card = &g.cards[c];
            if pred(card) {
                found = Some(found.map_or(card.id, |f| f.min(card.id)));
            }
            exhume_held |= card.id == CardId::Exhume;
        }
    }
    if found.is_some() {
        return found;
    }
    for m in g.mons.list.iter().filter(|m| alive(m)) {
        for &pw in &m.c.powers {
            if let PowerData::Stasis(f) = &g.powers[pw].data
                && let Some(c) = f.card
                && pred(&g.cards[c])
            {
                found = Some(found.map_or(g.cards[c].id, |f| f.min(g.cards[c].id)));
            }
        }
    }
    if found.is_some() || !exhume_held {
        return found;
    }
    p.exhaust
        .iter()
        .map(|&c| &g.cards[c])
        .filter(|c| pred(c))
        .map(|c| c.id)
        .min()
}

/// How a Power can reach the hand (the spec's list for Bird-Faced Urn, in its order), if any.
pub fn urn_source(g: &Game) -> Option<UrnSource> {
    use crate::generated::ids::PotionId;
    let power = |c: &crate::cards::Card| c.card_type() == crate::generated::enums::CardType::Power;
    if let Some(id) = reachable_card(g, power) {
        return Some(UrnSource::PowerCard(id));
    }
    let generator = |c: &crate::cards::Card| {
        matches!(
            c.id,
            CardId::Discovery | CardId::Venomology | CardId::WhiteNoise
        )
    };
    if let Some(id) = reachable_card(g, generator) {
        return Some(UrnSource::Generator(id));
    }
    for pw in [PowerId::Magnetism, PowerId::CreativeAI] {
        if crate::creature::has_power(g, Creature::Player, pw) {
            return Some(UrnSource::Power(pw));
        }
    }
    for r in [RelicId::DeadBranch, RelicId::NilrysCodex] {
        if has_relic(g, r) {
            return Some(UrnSource::Relic(r));
        }
    }
    [
        PotionId::PowerPotion,
        PotionId::ColorlessPotion,
        PotionId::EntropicBrew,
    ]
    .into_iter()
    .find(|&id| g.player.potions.iter().flatten().any(|q| q.id == id))
    .map(UrnSource::Potion)
}

/// The first rule-off condition that holds at `g`, in the spec's order. A pile condition names the
/// smallest card id that meets it ([`reachable_card`]).
pub fn rule_off(g: &Game) -> Option<RuleOff> {
    let p = &g.player;
    let heal = heal_matters(g);
    if let Some(id) = reachable_card(g, |c| kill_effect(c.id, heal)) {
        return Some(RuleOff::Card(id));
    }
    for r in RULE_OFF_RELICS {
        if has_relic(g, r) {
            return Some(RuleOff::Relic(r));
        }
    }
    if has_relic(g, RelicId::MeatOnTheBone) && meat_matters(g) {
        return Some(RuleOff::Relic(RelicId::MeatOnTheBone));
    }
    // The heal-based reasons switch the rule off only while a heal matters (the user,
    // 2026-10-07 late evening): Bird-Faced Urn, Bloody Idol, Regeneration.
    if heal
        && has_relic(g, RelicId::BirdFacedUrn)
        && let Some(u) = urn_source(g)
    {
        return Some(RuleOff::Urn(u));
    }
    let implant_pending = g.mons.list.iter().any(|m| {
        m.id == MonsterId::WrithingMass
            && alive(m)
            && matches!(&m.ai, MonsterAi::WrithingMass(f) if !f.used_mega_debuff)
    });
    if implant_pending && let Some(r) = IMPLANT_RELICS.into_iter().find(|&r| has_relic(g, r)) {
        return Some(RuleOff::Implant(r));
    }
    if heal
        && has_relic(g, RelicId::BloodyIdol)
        && g.mons
            .list
            .iter()
            .any(|m| matches!(m.id, MonsterId::Looter | MonsterId::Mugger) && alive(m))
    {
        return Some(RuleOff::BloodyIdolThief);
    }
    if heal && crate::creature::has_power(g, Creature::Player, PowerId::Regeneration) {
        return Some(RuleOff::Regeneration);
    }
    for &c in &p.hand {
        let id = g.cards[c].id;
        if matches!(
            id,
            CardId::JackOfAllTrades | CardId::Transmutation | CardId::ForeignInfluence
        ) {
            return Some(RuleOff::Generator(id));
        }
    }
    None
}

/// END TURN's exemption (the spec's): END TURN itself wins at this turn's end, so it is as free as
/// a card kill. Any of:
/// - Stone Calendar's counter is 7: it deals 52 to all enemies at this turn's end
///   (J:relics/StoneCalendar.java:38-47);
/// - a The Bomb power on the player is at 1: it explodes at this turn's end
///   (J:powers/TheBombPower.java:32-40);
/// - every remaining enemy (not dead, dying, escaped, escaping or half-dead; at least one) has
///   Poison at or above its HP. An Ironclad cannot poison (Poison Potion, Twisted Funnel and The
///   Specimen are Silent's); the Silent's sources reach it once ported (S10's leaf unit ports
///   PoisonPower and Deadly Poison; `sts-freekill-leak` with poison kills is the Silent's wave's,
///   risks.md R4).
pub fn end_turn_exempt(g: &Game) -> bool {
    let calendar = g
        .player
        .relics
        .iter()
        .any(|r| r.id == RelicId::StoneCalendar && r.counter == 7);
    let bomb = g
        .player
        .c
        .powers
        .iter()
        .any(|&pw| g.powers[pw].id == PowerId::TheBomb && g.powers[pw].amount == 1);
    let mut remaining = g
        .mons
        .list
        .iter()
        .filter(|m| alive(m) && !m.c.half_dead)
        .peekable();
    let poison = remaining.peek().is_some()
        && remaining.all(|m| {
            m.c.powers
                .iter()
                .any(|&pw| g.powers[pw].id == PowerId::Poison && g.powers[pw].amount >= m.c.hp)
        });
    calendar || bomb || poison
}

/// What [`Detector::compute`] found at a decision.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// The game is at a COMBAT_TURN decision (END TURN is legal); everything else is empty
    /// otherwise.
    pub at_turn: bool,
    /// The first rule-off condition that holds, if any: the set is then empty.
    pub rule_off: Option<RuleOff>,
    /// END TURN's exemption ([`end_turn_exempt`]).
    pub end_turn_exempt: bool,
    /// Whether the raw set was computed (always, unless the rule was off and the caller asked to
    /// skip it).
    pub raw_computed: bool,
}

/// The detector's buffers: a scratch game for the clones and the lists, reused (allocation-free
/// once warm: the clone is `clone_from`).
pub struct Detector {
    scratch: Game,
    legal: Vec<Input>,
    /// The raw set of the last [`Detector::compute`]: the free plays, before the rule-off
    /// conditions, in the legal list's order.
    pub raw: Vec<Input>,
    /// Every legal play's verdict, when asked for.
    pub verdicts: Vec<(Input, Verdict)>,
    /// How many of the raw set's plays read hidden state after their kill (allowed; module docs).
    pub post_kill: usize,
    /// The legal plays whose clone drew `aiRng` before the kill (any verdict), for the leak
    /// test's reseeding check (module docs).
    pub ai_reads: Vec<Input>,
    /// The legal plays exempt from the penalty (the counter relics, the user's rule): plays that
    /// advance a held counter relic ([`advances_counter`]) and do not kill for sure, i.e. are not
    /// won without a hidden read before the kill (a play whose win rests on hidden state counts
    /// as not killing: the exemption errs toward not penalizing and stays public).
    pub exempt: Vec<Input>,
}

impl Default for Detector {
    fn default() -> Self {
        Detector::new()
    }
}

impl Detector {
    pub fn new() -> Detector {
        Detector {
            scratch: Game::new(0),
            legal: Vec::with_capacity(128),
            raw: Vec::with_capacity(64),
            verdicts: Vec::new(),
            post_kill: 0,
            ai_reads: Vec::with_capacity(16),
            exempt: Vec::with_capacity(16),
        }
    }

    /// The free-kill set at `g`'s decision: the raw set into [`Detector::raw`] (and every play's
    /// verdict into [`Detector::verdicts`] with `verdicts`), the rule-off condition and END TURN's
    /// exemption. With `skip_when_off` and a rule-off condition holding, no play is cloned (the
    /// set is empty anyway; `raw_computed` false).
    pub fn compute(&mut self, g: &Game, skip_when_off: bool, verdicts: bool) -> Summary {
        self.raw.clear();
        self.verdicts.clear();
        self.post_kill = 0;
        self.ai_reads.clear();
        self.exempt.clear();
        input::legal_inputs_into(g, &mut self.legal);
        if !self.legal.contains(&Input::End) {
            return Summary::default();
        }
        let rule_off = rule_off(g);
        let mut s = Summary {
            at_turn: true,
            rule_off,
            end_turn_exempt: end_turn_exempt(g),
            raw_computed: false,
        };
        if skip_when_off && rule_off.is_some() {
            return s;
        }
        s.raw_computed = true;
        let before = RunState::of(g);
        for i in 0..self.legal.len() {
            let input = self.legal[i];
            if !matches!(input, Input::Play { .. }) {
                continue;
            }
            let v = play_verdict(g, &mut self.scratch, input, &before);
            if self.scratch.fk.ai_before_kill && v != Verdict::Havoc && v != Verdict::Illegal {
                self.ai_reads.push(input);
            }
            if v.is_free() {
                self.raw.push(input);
                self.post_kill += usize::from(self.scratch.fk.post_kill.is_some());
            }
            // Killing for sure: won with no hidden read before the kill (Havoc and an illegal
            // play return before any clone runs).
            let kills = !matches!(v, Verdict::Havoc | Verdict::Illegal)
                && self.scratch.fk.win.is_some()
                && self.scratch.fk.read.is_none();
            if let Input::Play { hand, .. } = input
                && !kills
                && advances_counter(g, g.player.hand[hand])
            {
                self.exempt.push(input);
            }
            if verdicts {
                self.verdicts.push((input, v));
            }
        }
        s
    }

    /// The set after the rule-off conditions: [`Detector::raw`], or empty under `summary`'s
    /// rule-off condition.
    pub fn set(&self, summary: &Summary) -> &[Input] {
        if summary.rule_off.is_some() {
            &[]
        } else {
            &self.raw
        }
    }
}

// ---- The search's probe (track FK-3b; notes/design.md "The search takes free kills as built") ----

/// What [`Detector::probe`] found at a decision.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Probe {
    /// The game is at a COMBAT_TURN decision; everything else is empty otherwise.
    pub at_turn: bool,
    /// A rule-off condition holds: the set is empty, no play was cloned.
    pub rule_off: bool,
    /// The policy's own play (`first`) is free: [`Detector::raw`] holds it alone, the other plays
    /// were not judged.
    pub first_free: bool,
}

/// Powers of the player under which a play can deal damage its card's displayed damage does not
/// show: the probe's prefilter ([`might_kill`]) always lets the detector run. Juggernaut (block
/// gains), Fire Breathing (a status or curse drawn), Panache (every fifth card), Sadistic Nature
/// (a debuff applied), A Thousand Cuts (THORNS to all enemies after every card,
/// J:powers/ThousandCutsPower.java:30-45); the replays of Double Tap, Duplication, Echo Form (the
/// turn's first card, J:powers/EchoPower.java), Burst (the next skill, J:powers/BurstPower.java:
/// Pressure Points twice) and Amplify (the next power, J:powers/AmplifyPower.java: Electrodynamics
/// twice); Storm (a Lightning channelled on each Power played, J:powers/StormPower.java), whose
/// channel into full slots evokes the leftmost orb. Not Static Discharge: it channels only on an
/// attack by another creature that is neither THORNS nor HP_LOSS
/// (J:powers/StaticDischargePower.java:25-29), which no play reaches before the turn ends (a
/// monster's thorns are THORNS, and the monsters attack only in their turn); a play that ends the
/// turn answers yes by its own entry (the review's recheck, note 11).
const PROBE_ALWAYS_POWERS: [PowerId; 11] = [
    PowerId::Juggernaut,
    PowerId::FireBreathing,
    PowerId::Panache,
    PowerId::Sadistic,
    PowerId::DoubleTap,
    PowerId::DuplicationPower,
    PowerId::ThousandCuts,
    PowerId::EchoForm,
    PowerId::Burst,
    PowerId::Amplify,
    PowerId::Storm,
];

/// Powers of a monster under which a play can take its HP beyond the displayed damage: Corpse
/// Explosion (the owner's death deals its max HP times the amount to all enemies,
/// J:powers/CorpseExplosionPower.java) and Choke (HP loss on each card played,
/// J:powers/ChokePower.java). Corpse Explosion's entry is redundant (a harmless yes): its chain
/// needs the holder killed first, and a play that kills the holder already meets the plain bound
/// (the smallest HP plus block), so it never decides (the review's recheck, note 11).
const PROBE_ALWAYS_MONSTER_POWERS: [PowerId; 2] = [PowerId::CorpseExplosionPower, PowerId::Choked];

/// Cards whose play can evoke an orb, so that a held Lightning's or Dark's evoke damage is not in
/// the displayed damage: the evoke cards (Dualcast, Multi-Cast, Fission, Recursion (`Redo`)) and
/// every card that channels an orb, since a channel into full slots evokes the leftmost first
/// (J:characters/AbstractPlayer.java `channelOrb`): Zap, Ball Lightning, Cold Snap, Coolheaded,
/// Glacier, Chill, Darkness, Doom and Gloom, Rainbow, Meteor Strike, Fusion, Electrodynamics,
/// Tempest, Recursion. (Any slot count: a card that channels more than one fills the free slots
/// and then evokes, review finding 1.) Not Chaos: its orb is drawn on `cardRandomRng` among
/// several before the channel (`AbstractOrb.getRandomOrb(true)`), a hidden read before any evoke,
/// so its play is never free.
const PROBE_ORB_CARDS: [CardId; 17] = [
    CardId::Dualcast,
    CardId::MultiCast,
    CardId::Fission,
    CardId::Redo,
    CardId::Zap,
    CardId::BallLightning,
    CardId::ColdSnap,
    CardId::Coolheaded,
    CardId::Glacier,
    CardId::Chill,
    CardId::Darkness,
    CardId::DoomAndGloom,
    CardId::Rainbow,
    CardId::MeteorStrike,
    CardId::Fusion,
    CardId::Electrodynamics,
    CardId::Tempest,
];

/// Cards that channel more than one orb, a Lightning or a Dark among them (Electrodynamics two or
/// three Lightning, Tempest X Lightning, Rainbow a Lightning, a Frost and a Dark): with no damaging
/// orb held the later channels can evoke the first, so they might whenever the player has an orb
/// slot.
const PROBE_MULTI_CHANNEL_CARDS: [CardId; 3] =
    [CardId::Electrodynamics, CardId::Tempest, CardId::Rainbow];

/// Cards that end the turn from the play (Vault, Meditate, Conclude: `PressEndTurnButtonAction`):
/// the turn's end runs in the play's clone, and an end-of-turn effect (Omega, The Bomb, a
/// Lightning's passive, Stone Calendar) can kill there, which the orchestrator's answer keeps a
/// free kill (review finding 2): such a play always might.
const PROBE_TURN_ENDING_CARDS: [CardId; 3] = [CardId::Vault, CardId::Meditate, CardId::Conclude];

/// The search probe's prefilter (track FK-3b): whether some single play here could win the
/// combat, a loose bound biased toward yes. A winning play kills at least one remaining monster
/// (alive, not half-dead, HP above 0; none left: yes), so it must deal at least the smallest
/// HP + block among them. A hand card's bound is its displayed damage per hit (`max_dmg[h]`, the
/// largest over the targets of `calculateCardDamage`, the env's `hand_dmg`; negative: not an
/// attack) times its hits: Twin Strike 2, Pummel and Sword Boomerang their magic number, Fiend
/// Fire the other cards in hand, an X cost the energy (+2 with Chemical X); the other classes'
/// ported multi-hit cards (S10b): Eviscerate 3, Riddle with Holes 5, Flying Sleeves 2, Rip and
/// Tear and Ragnarok their magic number, Flechettes the skills in hand, Finisher the attacks
/// played this turn plus one (one more than the Java's own count: loose), Bowling Bash the monsters
/// [`alive`] (a half-dead one too, which the card skips: loose), Dagger Spray, Glass Knife and Bane
/// 2, Tantrum and Expunger their magic number, Barrage the orbs held, Thunder Strike the Lightning
/// channelled this combat; Melter's bound is against HP alone (it removes the block first);
/// Judgement (a skill) kills a monster at or under its magic number outright, and Pressure Points
/// (`PathToVictory`) takes HP through Mark (a monster at or under its Mark plus the card's magic
/// number). A held Lightning or Dark orb with a card that evokes or channels in hand, a card that
/// channels several Lightning with any orb slot, a card that ends the turn, Tingsha (3 damage to
/// a random enemy on each discard, J:relics/Tingsha.java), and a monster's power of
/// [`PROBE_ALWAYS_MONSTER_POWERS`] answer yes. The property test
/// (`tests/it/free_kill_prefilter.rs`) checks the bound per class over random states. The
/// Boot adds 4 to a
/// hit (it raises the damage left after block to 5), and Pen Nib at 9 doubles every attack. Under
/// [`PROBE_ALWAYS_POWERS`], Charon's Ashes (any exhaust), Letter Opener at 2 (the third skill) or
/// Necronomicon still active this turn (its replay, under Pen Nib or Shuriken) the answer is yes. Only
/// a gate: a no means the line follows its policy, as without the probe; membership is always
/// the full detector's. Its blind spot is measured on sampled nodes (`sts_train.search`'s audit).
pub fn might_kill(g: &Game, max_dmg: &[i32]) -> bool {
    let p = &g.player;
    if p.c
        .powers
        .iter()
        .any(|&pw| PROBE_ALWAYS_POWERS.contains(&g.powers[pw].id))
    {
        return true;
    }
    if g.mons.list.iter().any(|m| {
        alive(m)
            && m.c
                .powers
                .iter()
                .any(|&pw| PROBE_ALWAYS_MONSTER_POWERS.contains(&g.powers[pw].id))
    }) {
        return true;
    }
    // An orb that deals damage when evoked (Lightning, Dark) and a hand card that evokes or
    // channels one; a card that channels several Lightning with an orb slot; a card that ends the
    // turn.
    let orbs = p.orbs.as_slice();
    let damaging_orb = orbs
        .iter()
        .any(|o| matches!(o.id, OrbId::Lightning | OrbId::Dark));
    if p.hand.iter().any(|&c| {
        let id = g.cards[c].id;
        (damaging_orb && PROBE_ORB_CARDS.contains(&id))
            || (p.max_orbs > 0 && PROBE_MULTI_CHANNEL_CARDS.contains(&id))
            || PROBE_TURN_ENDING_CARDS.contains(&id)
    }) {
        return true;
    }
    // Time Warp at 11: the next card played ends the turn (J:powers/TimeWarpPower.java,
    // `onAfterUseCard`), so every play is a turn-ending one (above). Not for the Ironclad: no
    // answer of the rule may change for it while it trains on `main` (its own miss, The Bomb or
    // Combust under Time Warp, is recorded in mc-s10b-core2.md "Found" for the switch point).
    if g.player.class != crate::generated::enums::PlayerClass::Ironclad
        && g.mons.list.iter().any(|m| {
            alive(m)
                && m.c
                    .powers
                    .iter()
                    .any(|&pw| g.powers[pw].id == PowerId::TimeWarp && g.powers[pw].amount >= 11)
        })
    {
        return true;
    }
    // Tingsha: a discard during the play hits a random enemy for 3.
    if has_relic(g, RelicId::Tingsha) {
        return true;
    }
    // Charon's Ashes (any exhaust), Letter Opener at 2 (the third skill), and Necronomicon while
    // still active this turn (its replay can meet Pen Nib's doubling or Shuriken's Strength, which
    // the displayed damage does not show; the review's blind-spot tests).
    if p.relics.iter().any(|r| {
        r.id == RelicId::CharonsAshes
            || (r.id == RelicId::LetterOpener && r.counter == 2)
            || matches!(&r.data, crate::relics::RelicData::Necronomicon(f) if f.activated)
    }) {
        return true;
    }
    let remaining = || {
        g.mons
            .list
            .iter()
            .filter(|m| alive(m) && !m.c.half_dead && m.c.hp > 0)
    };
    let Some(need) = remaining()
        .map(|m| m.c.hp.saturating_add(m.c.block.max(0)))
        .min()
    else {
        return true;
    };
    // Melter's need: RemoveAllBlockAction comes before its hit (J:cards/blue/Melter.java:34-35).
    let need_hp = remaining().map(|m| m.c.hp).min().unwrap_or(need);
    // Judgement: JudgementAction kills a monster whose HP is at or under the cutoff
    // (J:actions/watcher/JudgementAction.java:21-22).
    // Pressure Points: ApplyPowerAction(Mark magic) on the target, then TriggerMarksAction: each
    // marked monster loses HP equal to its Mark (J:cards/purple/PressurePoints.java:39-40,
    // J:powers/watcher/MarkPower.java).
    let mark = |m: &Monster| -> i32 {
        m.c.powers
            .iter()
            .filter(|&&pw| g.powers[pw].id == PowerId::PathToVictoryPower)
            .map(|&pw| g.powers[pw].amount.max(0))
            .sum()
    };
    if p.hand.iter().any(|&c| {
        let card = &g.cards[c];
        (card.id == CardId::Judgement && remaining().any(|m| m.c.hp <= card.magic))
            || (card.id == CardId::PathToVictory
                && remaining().any(|m| m.c.hp <= mark(m).saturating_add(card.magic.max(0))))
    }) {
        return true;
    }
    let min_five = has_relic(g, RelicId::Boot);
    let double = p
        .relics
        .iter()
        .any(|r| r.id == RelicId::PenNib && r.counter == 9);
    let x_hits = p.energy.max(0)
        + if has_relic(g, RelicId::ChemicalX) {
            2
        } else {
            0
        };
    for (h, &c) in p.hand.iter().enumerate().take(max_dmg.len()) {
        let d = max_dmg[h];
        if d < 0 {
            continue;
        }
        let card = &g.cards[c];
        // The Boot raises a hit's damage after block to 5: against block a hit can take up to
        // 4 more HP than its displayed damage leaves (Pommel Strike's 9 into 5 block and 5 HP).
        let per_hit = if min_five && d > 0 { d + 4 } else { d };
        let hits = match card.id {
            CardId::TwinStrike
            | CardId::FlyingSleeves
            | CardId::DaggerSpray
            | CardId::GlassKnife
            | CardId::Bane => 2,
            CardId::Eviscerate => 3,
            CardId::RiddleWithHoles => 5,
            CardId::Pummel
            | CardId::SwordBoomerang
            | CardId::RipAndTear
            | CardId::Ragnarok
            | CardId::Tantrum
            | CardId::Expunger => card.magic.max(1),
            // BarrageAction: one hit per orb that is not an empty slot.
            CardId::Barrage => orbs.iter().filter(|o| o.id != OrbId::Empty).count() as i32,
            // ThunderStrike.applyPowers: one hit per Lightning channelled this combat.
            CardId::ThunderStrike => g.am.orbs_channeled_this_combat.0[OrbId::Lightning.index()],
            CardId::FiendFire => (p.hand.len() as i32 - 1).max(0),
            // FlechetteAction: one hit per skill in hand once the card has left it.
            CardId::Flechettes => p
                .hand
                .iter()
                .filter(|&&o| g.cards[o].card_type() == crate::generated::enums::CardType::Skill)
                .count() as i32,
            // DamagePerAttackPlayedAction counts the attacks of `cardsPlayedThisTurn` (this one
            // among them) less one (J:actions/unique/DamagePerAttackPlayedAction.java:33): the
            // bound adds one to the attacks played before it, one high (loose).
            CardId::Finisher => {
                1 + g
                    .am
                    .cards_played_this_turn
                    .iter()
                    .filter(|&&o| {
                        g.cards[o].card_type() == crate::generated::enums::CardType::Attack
                    })
                    .count() as i32
            }
            // BowlingBash.use: one hit per monster not `isDeadOrEscaped`; `alive` also counts a
            // half-dead one, which the card skips (loose).
            CardId::BowlingBash => g.mons.list.iter().filter(|m| alive(m)).count() as i32,
            _ if card.cost == -1 => x_hits,
            _ => 1,
        };
        let bound = per_hit
            .saturating_mul(hits)
            .saturating_mul(if double { 2 } else { 1 });
        let need = if card.id == CardId::Melter {
            need_hp
        } else {
            need
        };
        if bound >= need {
            return true;
        }
    }
    false
}

/// Whether hand cards `a` and `b` are one card for the detector: every logic field equal but the
/// object identities (`uid`, `uuid`) and the displayed multi-damage array (a play recomputes it).
/// Two such cards give every target the same verdict, so the probe judges the first alone.
pub fn same_card(g: &Game, a: usize, b: usize) -> bool {
    let (x, y) = (&g.cards[g.player.hand[a]], &g.cards[g.player.hand[b]]);
    if x.id != y.id {
        return false;
    }
    let mut z = x.clone();
    z.uid = y.uid;
    z.uuid = y.uuid;
    z.multi_damage = y.multi_damage;
    z == *y
}

/// The verdicts a probe caches per (hand card, target): hand rows by targets (none, then monster
/// list index 0..).
const PROBE_HANDS: usize = 10;
const PROBE_TARGETS: usize = 8;

impl Detector {
    /// The search's probe (track FK-3b): the free-kill set at `g`'s decision, as [`Detector::set`]
    /// after [`Detector::compute`] gives it, into [`Detector::raw`], judged more cheaply: no play
    /// is cloned under a rule-off condition; `first` (the policy's own choice, a legal play) is
    /// judged first and, when free, alone ([`Probe::first_free`]); and a hand card identical to an
    /// earlier one ([`same_card`]) takes that card's verdict for the same target.
    pub fn probe(&mut self, g: &Game, first: Option<Input>) -> Probe {
        input::legal_inputs_into(g, &mut self.legal);
        self.probe_loaded(g, first)
    }

    /// The same probe when the caller has already enumerated the legal inputs of
    /// this decision. `legal` must be the complete engine list at `g`, including
    /// plays masked by the caller. The set in `raw` follows that list's order.
    pub fn probe_with_legal(&mut self, g: &Game, first: Option<Input>, legal: &[Input]) -> Probe {
        self.legal.clear();
        self.legal.extend_from_slice(legal);
        self.probe_loaded(g, first)
    }

    fn probe_loaded(&mut self, g: &Game, first: Option<Input>) -> Probe {
        self.raw.clear();
        self.verdicts.clear();
        self.post_kill = 0;
        self.ai_reads.clear();
        self.exempt.clear();
        if !self.legal.contains(&Input::End) {
            return Probe::default();
        }
        if rule_off(g).is_some() {
            return Probe {
                at_turn: true,
                rule_off: true,
                first_free: false,
            };
        }
        let mut before = None;
        let first = first.filter(|f| matches!(f, Input::Play { .. }) && self.legal.contains(f));
        // 0 unknown, 1 free, 2 not free
        let mut known = [[0u8; PROBE_TARGETS]; PROBE_HANDS];
        let slot = |i: Input| match i {
            Input::Play { hand, target } => {
                let t = target.map_or(0, |t| t + 1);
                (hand < PROBE_HANDS && t < PROBE_TARGETS).then_some((hand, t))
            }
            _ => None,
        };
        if let Some(f) = first {
            let free = verdict_cached(g, &mut self.scratch, f, &mut before).is_free();
            if free {
                self.raw.push(f);
                return Probe {
                    at_turn: true,
                    rule_off: false,
                    first_free: true,
                };
            }
            if let Some((h, t)) = slot(f) {
                known[h][t] = 2;
            }
        }
        for i in 0..self.legal.len() {
            let input = self.legal[i];
            let Input::Play { hand, target } = input else {
                continue;
            };
            let at = slot(input);
            let mut verdict = at.map_or(0, |(h, t)| known[h][t]);
            if verdict == 0
                && let Some((_, t)) = at
                && let Some(twin) = (0..hand).find(|&h| same_card(g, h, hand))
            {
                let twin_input = Input::Play { hand: twin, target };
                verdict = known[twin][t];
                if verdict == 0 && self.legal.contains(&twin_input) {
                    let free =
                        verdict_cached(g, &mut self.scratch, twin_input, &mut before).is_free();
                    verdict = if free { 1 } else { 2 };
                    known[twin][t] = verdict;
                }
            }
            if verdict == 0 {
                let free = verdict_cached(g, &mut self.scratch, input, &mut before).is_free();
                verdict = if free { 1 } else { 2 };
            }
            if let Some((h, t)) = at {
                known[h][t] = verdict;
            }
            if verdict == 1 {
                self.raw.push(input);
            }
        }
        Probe {
            at_turn: true,
            rule_off: false,
            first_free: false,
        }
    }
}
