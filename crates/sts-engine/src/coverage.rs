//! Java: (none; M1 plan `docs/research/2026-09-27-m1-plan.md` §3 and Decision 16) — lockstep
//! coverage: which rare mechanics ([`Cov`] keys), monster moves and getMove leaves an episode
//! reached, so a campaign can prove it exercised what it claims (`sts-diff --must-hit`).
//!
//! **Observation only.** The counters live in `Game::coverage` with the cargo feature
//! `coverage`, are fixed-size (they never allocate) and are never read by engine logic: the
//! determinism set is byte-identical with and without the feature. Without the feature the
//! field does not exist and the macros compile to nothing ([`COMPILED`] says which build this
//! is).
//!
//! **Where counts come from:**
//! - `ev` keys: [`cov!`](crate::cov)`(g, Cov::X)` on a `&mut Game` event path, only where
//!   `hand_dmg`, the action mask and the legal-list computation never reach (Decision 16);
//! - `obs` keys: [`observe_decision`], once per exposed decision and once at the terminal
//!   (called from `settle::run_until_decision`);
//! - moves: [`cov_move!`](crate::cov_move) in `monsters::take_turn`, indexed by
//!   `generated::monsters::MOVES`;
//! - getMove leaves: [`cov_leaf!`](crate::cov_leaf)`(g, MonsterId::X, leaf)`, where `leaf`
//!   indexes the monster file's `AI_LEAVES` (A0 leaves only), which `monsters::ai_leaves`
//!   exposes.
//!
//! **Sets** (plan §3): each key belongs to some of `tl`, `ts`, `tb` (the content tracks) and
//! `x` (cross-track: TW, INT and E2 only). [`must_hit`] lists what a campaign must hit: the
//! [`Status::R`] keys of a set, or for [`CovSet::M1`] every R key plus every move and leaf of
//! the monster classes M1 adds ([`crate::presets::M1_NEW_MONSTERS`]). F keys are named by
//! fixtures' `must_hit` instead; U keys are unreachable in M1 (a Decision-15 java-cited test
//! covers them, and a later milestone re-arms them).
//!
//! **Names** ([`Key::name`], the JSON export and `--must-hit LIST`): a [`Cov`] key by its
//! variant name (`SingleLegalEnd`), a move as `move:<monster id>:<constant>` and a leaf as
//! `leaf:<monster id>:<AI_LEAVES entry>`, where the monster id is `MonsterId::java_id`
//! (`move:FuzzyLouseNormal:BITE`).

use std::fmt;

use crate::canonical::json::Value;
use crate::game::Game;
use crate::generated::ids::MonsterId;
use crate::generated::monsters::{MOVES, MoveId};
use crate::settle::Decision;

/// Whether this build records coverage (the `coverage` feature).
pub const COMPILED: bool = cfg!(feature = "coverage");

/// Move counters: one per `generated::monsters::MOVES` entry (Decision 16).
pub const MOVE_SLOTS: usize = 256;
/// getMove-leaf counters per monster class: a monster's `AI_LEAVES` has at most this many.
pub const LEAF_SLOTS: usize = 16;

const _: () = assert!(MOVES.len() <= MOVE_SLOTS);

/// How a key must be covered in M1 (plan §3 legend).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    /// Must be hit by lockstep (a track campaign's `--must-hit`, or the E2 union for `m1`).
    R,
    /// Fixture-only: too rare for lockstep, so a jar fixture's `must_hit` must name it.
    F,
    /// Unreachable with M1 content: a Decision-15 java-cited test pins the branch, and a later
    /// milestone's must-hit re-arms the key.
    U,
}

/// Where a key is counted (plan §3 "Site").
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Site {
    /// [`cov!`](crate::cov) on an event path.
    Ev,
    /// [`observe_decision`], from the decision state.
    Obs,
}

/// A coverage set: whose campaigns must hit a key ([`must_hit`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CovSet {
    /// Track TL (Louses, Fungi Beast, Curl Up, Spore Cloud).
    Tl,
    /// Track TS (Slavers, Entangled, Artifact, Clockwork Souvenir).
    Ts,
    /// Track TB (slimes, Slimed, Frail, ShowCardAndAddToDiscardEffect).
    Tb,
    /// Cross-track keys: TW, INT and E2 only.
    X,
    /// Every R key of every set, plus the moves and getMove leaves of the monster classes M1
    /// adds (evaluated over the union of the E2 campaigns).
    M1,
}

impl CovSet {
    pub const ALL: [CovSet; 5] = [CovSet::Tl, CovSet::Ts, CovSet::Tb, CovSet::X, CovSet::M1];

    /// The name `--must-hit` takes.
    pub const fn name(self) -> &'static str {
        match self {
            CovSet::Tl => "tl",
            CovSet::Ts => "ts",
            CovSet::Tb => "tb",
            CovSet::X => "x",
            CovSet::M1 => "m1",
        }
    }

    pub fn from_name(s: &str) -> Option<CovSet> {
        CovSet::ALL.into_iter().find(|c| c.name() == s)
    }
}

/// The membership sets of a [`Cov`] key: a bitset over `tl`, `ts`, `tb`, `x`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sets(u8);

impl Sets {
    pub const EMPTY: Sets = Sets(0);
    pub const TL: Sets = Sets(1);
    pub const TS: Sets = Sets(2);
    pub const TB: Sets = Sets(4);
    pub const X: Sets = Sets(8);
    /// Plan §3's "all": every track set and `x`.
    pub const ALL: Sets = Sets(15);

    pub const fn with(self, other: Sets) -> Sets {
        Sets(self.0 | other.0)
    }

    /// Whether the key belongs to a membership set (`tl`, `ts`, `tb`, `x`). Every key "belongs"
    /// to `m1`; whether `m1` requires it is its [`Status`]'s business ([`must_hit`]).
    pub const fn contains(self, set: CovSet) -> bool {
        let bit = match set {
            CovSet::Tl => Sets::TL.0,
            CovSet::Ts => Sets::TS.0,
            CovSet::Tb => Sets::TB.0,
            CovSet::X => Sets::X.0,
            CovSet::M1 => return true,
        };
        self.0 & bit != 0
    }
}

/// Defines [`Cov`] from one table: `Name: status, site, [sets];` per key, in plan §3 order.
macro_rules! cov_keys {
    ($($(#[doc = $doc:expr])* $name:ident: $status:ident, $site:ident, [$($set:ident),+];)+) => {
        /// A coverage key (plan §3). The table in `coverage.rs` gives each key's status, site
        /// and sets; each doc names the owner that places the site.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u8)]
        pub enum Cov {
            $($(#[doc = $doc])* $name,)+
        }

        /// The number of [`Cov`] keys.
        pub const N_COV: usize = [$(Cov::$name),+].len();

        impl Cov {
            /// Every key, in declaration (plan §3) order: `Cov::ALL[k.index()] == k`.
            pub const ALL: [Cov; N_COV] = [$(Cov::$name),+];

            /// The variant name, as `--must-hit` and the JSON export write it.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Cov::$name => stringify!($name),)+
                }
            }

            pub const fn status(self) -> Status {
                match self {
                    $(Cov::$name => Status::$status,)+
                }
            }

            pub const fn site(self) -> Site {
                match self {
                    $(Cov::$name => Site::$site,)+
                }
            }

            pub const fn sets(self) -> Sets {
                match self {
                    $(Cov::$name => Sets::EMPTY$(.with(Sets::$set))+,)+
                }
            }
        }
    };
}

cov_keys! {
    /// Curl Up fired (`J:powers/CurlUpPower.java:28-39`). Site: `curl_up_power::on_attacked` (TL).
    CurlUpTriggered: R, Ev, [TL];
    /// Curl Up with `damageAmount == currentHealth` on a Louse that is not the last monster alive
    /// (the `<` boundary). Site (TL).
    CurlUpExactLethalNonLast: F, Ev, [TL];
    /// Curl Up's `damageAmount > 0` test failed. Site (TL).
    CurlUpZeroDamage: U, Ev, [TL];
    /// Curl Up's `!triggered` test failed. Site (TL).
    CurlUpAlreadyTriggered: U, Ev, [TL];
    /// Curl Up's `info.owner != null && type == NORMAL` test failed. Site (TL).
    CurlUpNonNormalOrNoOwner: U, Ev, [TL];
    /// A Louse's move 3 opened it (`ChangeState("OPEN")`) before the bite. Site: Louse
    /// `take_turn` (TL).
    LouseOpensBeforeBite: R, Ev, [TL];
    /// A Louse's move 4 while closed (`ChangeState("REAR")`). Site: Louse `take_turn` (TL).
    LouseRearClosed: R, Ev, [TL];
    /// A Louse's move 4 while open (`ChangeState("REAR_IDLE")`). Site: Louse `take_turn` (TL).
    LouseRearIdle: R, Ev, [TL];
    /// Spore Cloud's death hook queued Vulnerable on the player. Site (TL).
    SporeCloudApplied: R, Ev, [TL];
    /// Spore Cloud's death hook skipped because `isBattleEnding()`. Site (TL).
    SporeCloudSkippedBattleEnding: R, Ev, [TL];
    /// A debuff stacked onto an instance whose `justApplied` is still set (two LouseDefensive
    /// Weakens in one monster turn). Site: the ApplyPowerAction stack path (TS places it; TL must
    /// hit it).
    DebuffStackedWhileJustApplied: R, Ev, [TL];
    /// A debuff re-applied onto an instance whose `justApplied` was already cleared (no grace
    /// round). Site: the ApplyPowerAction stack path (TS).
    DebuffStackedAfterClear: R, Ev, [TL, TS, TB];
    /// Weak's `atEndOfRound` cleared `justApplied`. Site: `weak_power` (S0a-1).
    WeakJustAppliedCleared: R, Ev, [TL, TS, TB];
    /// Weak's `atEndOfRound` queued `ReducePowerAction`. Site: `weak_power` (S0a-1).
    WeakReduced: R, Ev, [TL, TS, TB];
    /// A Reduce took Weak to 0 and removed it. Site: `weak_power` (S0a-1).
    WeakRemovedViaReduce: R, Ev, [TL, TS, TB];
    /// Frail's `atEndOfRound` cleared `justApplied`. Site: `frail_power` (TB).
    FrailJustAppliedCleared: R, Ev, [TB];
    /// Frail's `atEndOfRound` queued `ReducePowerAction`. Site: `frail_power` (TB).
    FrailReduced: R, Ev, [TB];
    /// A Reduce took Frail to 0 and removed it. Site: `frail_power` (TB).
    FrailRemovedViaReduce: R, Ev, [TB];
    /// A monster applied Vulnerable to the player. Site: `vulnerable_power` (S0a-1).
    VulnMonsterSourcedOnPlayer: R, Ev, [TL, TS];
    /// Vulnerable on the player: `atEndOfRound` cleared `justApplied`. Site: `vulnerable_power`
    /// (S0a-1).
    VulnOnPlayerCleared: R, Ev, [TL, TS];
    /// Vulnerable on the player: `atEndOfRound` queued `ReducePowerAction`. Site:
    /// `vulnerable_power` (S0a-1).
    VulnOnPlayerReduced: R, Ev, [TL, TS];
    /// Vulnerable on the player: a Reduce took it to 0 and removed it. Site: `vulnerable_power`
    /// (S0a-1).
    VulnOnPlayerRemovedViaReduce: R, Ev, [TL, TS];
    /// Weak, Frail or Vulnerable `atEndOfRound` took the `amount == 0` branch (a direct
    /// `RemoveSpecificPowerAction`); the three powers' sites share this key. Site (S0a-1 for
    /// Weak and Vulnerable, TB for Frail).
    DebuffRemoveAtAmount0: U, Ev, [TS];
    /// Artifact's `onSpecificTrigger` took the `amount <= 0` branch. Site (TS).
    ArtifactAmountLe0: U, Ev, [TS];
    /// Entangled removed at the end of the player's turn. Site: `entangle_power` (TS).
    EntangledRemoved: R, Ev, [TS];
    /// A decision with Entangled on the player and an attack in hand. Site: `observe_decision`
    /// (S0a-1).
    EntangledBlocksAttack: R, Obs, [TS];
    /// A decision whose only legal input is END. Site: `observe_decision` (S0a-1).
    SingleLegalEnd: R, Obs, [ALL];
    /// Artifact negated Weak. Site: the ApplyPowerAction Artifact branch (TS).
    ArtifactNegatedWeak: R, Ev, [TS];
    /// Artifact negated Vulnerable. Site: the ApplyPowerAction Artifact branch (TS).
    ArtifactNegatedVuln: R, Ev, [TS];
    /// Artifact negated Entangled. Site: the ApplyPowerAction Artifact branch (TS).
    ArtifactNegatedEntangled: R, Ev, [TS];
    /// Artifact negated Frail (needs TS's Artifact and TB's Frail). Site: the ApplyPowerAction
    /// Artifact branch (TS).
    ArtifactNegatedFrail: R, Ev, [X];
    /// A second Clockwork Souvenir stacked Artifact. Site (TS).
    ArtifactStackedBySecondSouvenir: R, Ev, [TS];
    /// Artifact reduced and kept (amount was above 1). Site (TS).
    ArtifactReducedKept: R, Ev, [TS];
    /// Artifact reduced to 0 and removed. Site (TS).
    ArtifactReduceRemoves: R, Ev, [TS];
    /// ApplyPowerAction's priority sort put a new power before an existing one. Site: APA (TS).
    PowerSortMovedNewPower: R, Ev, [TS, TB];
    /// `MakeTempCardInDiscardAction` created a Slimed. Site: MakeTemp (S0a-1).
    SlimedCreated: R, Ev, [TB];
    /// A `ShowCardAndAddToDiscardEffect` completed. Site: `vfx::complete` (S0a-1).
    ShowCardReleased: R, Ev, [TB];
    /// Slimed was played. Site: `use_card_action` (S0a-1).
    SlimedPlayed: R, Ev, [TB];
    /// A played card was exhausted by `UseCardAction`. Site: `use_card_action` (S0a-1).
    CardExhaustedOnUse: R, Ev, [TB];
    /// An `ExhaustCardEffect` completed. Site: `vfx::complete` (S0a-1).
    ExhaustCardEffectReleased: R, Ev, [TB];
    /// A reshuffle moved a status card into the draw pile. Site: `empty_deck_shuffle_action`
    /// (S0a-1).
    ReshuffleWithStatus: R, Ev, [TB];
    /// A ShowCard's card was reshuffled out of the discard pile in the same step, before the
    /// effect released it. Site: ShowCard `complete` (TB). F since R-FX's turn-start release
    /// (2026-10-01; it was R): M1's only ShowCards are the slimes' Slimed copies, made in the
    /// monster turn and now released before the turn-start draw can reshuffle them, so the
    /// fixture `tb/anger_copy_reshuffled_into_hand` reaches it within a player-turn step.
    ShowCardMovedBeforeRelease: F, Ev, [TB];
    /// The discard soul of a ShowCard landed on a card that is in the hand. Site: ShowCard
    /// `complete` (TB). Named by `tb/anger_copy_reshuffled_into_hand` since R-FX's turn-start
    /// release (2026-10-01), for the same reason.
    DiscardSoulHitsHandCard: F, Ev, [TB];
    /// R-FX's end-of-turn draw release ran: a `DrawCardAction` updated after the player's turn
    /// was over (Dark Embrace on an ethereal card's exhaust, Evolve; Runic Cube's, Centennial
    /// Puzzle's and Gremlin Horn's draws at the end of the turn or in the monster turn) found
    /// DEFERRED effects pending and completed them before drawing (Nilry's Codex's draw-pile
    /// copy, Pride's). Site: `DrawCardAction::update` (2026-10-11; the fixture
    /// `w3a/codex_corruption_end_of_turn_draw`).
    DeferredReleasedAtEndOfTurnDraw: F, Ev, [TB];
    /// A DEATH terminal with a MakeTemp action still queued (its template card held only by the
    /// action). Site: `observe_decision` (S0a-1).
    TemplateHeldByQueuedActionAtDeath: R, Obs, [TB];
    /// A decision with Frail on the player and a block card in hand. Site: `observe_decision`
    /// (S0a-1).
    FrailWithBlockCardInHand: R, Obs, [TB];
    /// `MakeTempCardInDiscardAction` with `numCards >= 6` (the effect loop is skipped). Site
    /// (TB).
    MakeTempNumCardsGe6: U, Ev, [TB];
    /// A terminal with a logic effect still pending. Site: `observe_decision` (S0a-1).
    EffectPendingAtTerminal: U, Obs, [TB];
    /// A decision with Strength and Weak both on the player. Site: `observe_decision` (S0a-1).
    StrAndWeakOnPlayer: U, Obs, [TB];
    /// A monster of a group died while the fight went on. Site: `abstract_monster::die` (S0a-1).
    GroupDeathMidFight: R, Ev, [ALL];
    /// The last kill of a combat with the action queue still busy. Site:
    /// `clear_post_combat_actions` (S0a-1).
    LastKillBusyQueue: R, Ev, [ALL];
    /// Exordium Wildlife's strong pick was FungiBeast (`miscRng.random(0, 1) == 0`). Site:
    /// `bottom_wildlife` (TW).
    WildlifeStrong0: R, Ev, [X];
    /// Exordium Wildlife's strong pick was JawWorm (1). Site: `bottom_wildlife` (TW).
    WildlifeStrong1: R, Ev, [X];
    /// Exordium Wildlife's weak pick was a Louse (`miscRng.random(0, 2) == 0`). Site:
    /// `bottom_wildlife` (TW).
    WildlifeWeak0: R, Ev, [X];
    /// Exordium Wildlife's weak pick was SpikeSlime_M (1). Site: `bottom_wildlife` (TW).
    WildlifeWeak1: R, Ev, [X];
    /// Exordium Wildlife's weak pick was AcidSlime_M (2). Site: `bottom_wildlife` (TW).
    WildlifeWeak2: R, Ev, [X];
    /// A SHOP screen decision offering Prismatic Shard in an unsold relic slot (R-SHARD,
    /// docs/DEVIATIONS.md §8: shown, its purchase never legal). Site: `observe_decision` (the
    /// user's 2026-10-07 rule; out-of-combat, so U for M1's sets: name it in a run campaign's
    /// `--must-hit`).
    ShopOffersPrismaticShard: U, Obs, [X];
    /// The final act (docs/research/2026-10-07-act4-plan.md; out-of-combat and behind
    /// `final_act`, so U for M1's sets: name them in a `--final-act` run campaign's `--must-hit`).
    /// The burning elite's buff rolled (`MonsterRoomElite.applyEmeraldEliteBuff`). Site:
    /// `monster_room_elite::apply_emerald_elite_buff`.
    EmeraldEliteBuffed: U, Ev, [X];
    /// The campfire's Recall was used (`RecallOption.useOption`). Site: `ui::campfire::use_option`.
    RecallChosen: U, Ev, [X];
    /// `ObtainKeyEffect` completed with the ruby key. Site: `vfx::obtain_key_effect::update`.
    RubyKeyObtained: U, Ev, [X];
    /// `ObtainKeyEffect` completed with the emerald key. Site: `vfx::obtain_key_effect::update`.
    EmeraldKeyObtained: U, Ev, [X];
    /// `ObtainKeyEffect` completed with the sapphire key. Site: `vfx::obtain_key_effect::update`.
    SapphireKeyObtained: U, Ev, [X];
    /// A chest's relic was claimed while its sapphire key was on offer: the key item is done
    /// and ignored (`RewardItem.claimReward`'s RELIC link). Site: `reward_item::claim_reward`.
    SapphireKeyForgone: U, Ev, [X];
    /// SpireHeart's door opened with the three keys and TheEnding was built (Act 4). Site:
    /// `dungeons::next_dungeon`.
    TheEndingEntered: U, Ev, [X];
}

impl Cov {
    pub const fn index(self) -> usize {
        self as usize
    }

    pub fn from_name(s: &str) -> Option<Cov> {
        Cov::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// A unit of coverage: a [`Cov`] key, a monster move, or a getMove leaf.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Cov(Cov),
    /// A `generated::monsters::MOVES` entry.
    Move(MoveId),
    /// Entry `.1` of the monster class's `AI_LEAVES`.
    Leaf(MonsterId, u8),
}

impl Key {
    /// The key's name (module docs): `SingleLegalEnd`, `move:JawWorm:CHOMP`,
    /// `leaf:<monster id>:<leaf>`. A leaf beyond the class's `AI_LEAVES` is written `#<index>`.
    pub fn name(self) -> String {
        match self {
            Key::Cov(k) => k.name().to_string(),
            Key::Move(m) => {
                let d = m.def();
                format!("move:{}:{}", d.monster.java_id(), d.name)
            }
            Key::Leaf(mon, i) => match crate::monsters::ai_leaves(mon).get(usize::from(i)) {
                Some(leaf) => format!("leaf:{}:{leaf}", mon.java_id()),
                None => format!("leaf:{}:#{i}", mon.java_id()),
            },
        }
    }

    /// The key a [`Key::name`] names (`None` for an unknown name).
    pub fn from_name(s: &str) -> Option<Key> {
        if let Some(rest) = s.strip_prefix("move:") {
            let (mon, name) = rest.split_once(':')?;
            let mon = MonsterId::from_java_id(mon)?;
            let i = MOVES
                .iter()
                .position(|d| d.monster == mon && d.name == name)?;
            return Some(Key::Move(MoveId(i as u16)));
        }
        if let Some(rest) = s.strip_prefix("leaf:") {
            let (mon, leaf) = rest.split_once(':')?;
            let mon = MonsterId::from_java_id(mon)?;
            let i = match leaf.strip_prefix('#') {
                Some(n) => n.parse().ok()?,
                None => crate::monsters::ai_leaves(mon)
                    .iter()
                    .position(|l| *l == leaf)?,
            };
            if i >= LEAF_SLOTS {
                return None;
            }
            return Some(Key::Leaf(mon, i as u8));
        }
        Cov::from_name(s).map(Key::Cov)
    }
}

/// What a campaign over `set` must hit (plan §3 "How `--must-hit` is evaluated"): the
/// [`Status::R`] keys of the set; for [`CovSet::M1`], every R key, every move of the monster
/// classes M1 adds (`presets::M1_NEW_MONSTERS`) and every leaf their `AI_LEAVES` declare. F and
/// U keys are never required here. The order is key order, then `MOVES` order, then leaves by
/// class.
pub fn must_hit(set: CovSet) -> impl Iterator<Item = Key> {
    let m1 = set == CovSet::M1;
    let new_class = move |id: MonsterId| m1 && crate::presets::M1_NEW_MONSTERS.contains(&id);
    let keys = Cov::ALL
        .into_iter()
        .filter(move |k| k.status() == Status::R && k.sets().contains(set))
        .map(Key::Cov);
    let moves = MOVES
        .iter()
        .enumerate()
        .filter(move |(_, d)| new_class(d.monster))
        .map(|(i, _)| Key::Move(MoveId(i as u16)));
    let leaves = crate::presets::M1_NEW_MONSTERS
        .iter()
        .copied()
        .filter(move |&id| new_class(id))
        .flat_map(|id| {
            (0..crate::monsters::ai_leaves(id).len()).map(move |i| Key::Leaf(id, i as u8))
        });
    keys.chain(moves).chain(leaves)
}

/// The coverage counters of one game (`Game::coverage` with the `coverage` feature). Counts
/// saturate at `u32::MAX`.
#[derive(Clone, PartialEq, Eq)]
pub struct Coverage {
    keys: [u32; N_COV],
    moves: [u32; MOVE_SLOTS],
    leaves: [[u32; LEAF_SLOTS]; MonsterId::COUNT],
}

impl Default for Coverage {
    fn default() -> Coverage {
        Coverage::new()
    }
}

impl Coverage {
    pub const fn new() -> Coverage {
        Coverage {
            keys: [0; N_COV],
            moves: [0; MOVE_SLOTS],
            leaves: [[0; LEAF_SLOTS]; MonsterId::COUNT],
        }
    }

    /// Counts a [`Cov`] key ([`cov!`](crate::cov)).
    pub fn hit(&mut self, k: Cov) {
        let c = &mut self.keys[k.index()];
        *c = c.saturating_add(1);
    }

    /// Counts a move ([`cov_move!`](crate::cov_move)).
    pub fn hit_move(&mut self, m: MoveId) {
        let c = &mut self.moves[usize::from(m.0)];
        *c = c.saturating_add(1);
    }

    /// Counts the move a monster class's `byte` names; a byte that is not one of the class's
    /// `MOVES` constants is not counted (returns false).
    pub fn hit_move_byte(&mut self, monster: MonsterId, byte: i8) -> bool {
        match MoveId::of(monster, byte) {
            Some(m) => {
                self.hit_move(m);
                true
            }
            None => false,
        }
    }

    /// Counts entry `leaf` of a monster class's `AI_LEAVES` ([`cov_leaf!`](crate::cov_leaf)).
    /// Panics if `leaf >= LEAF_SLOTS`.
    pub fn hit_leaf(&mut self, monster: MonsterId, leaf: usize) {
        let c = &mut self.leaves[monster.index()][leaf];
        *c = c.saturating_add(1);
    }

    /// How often `key` was counted.
    pub fn count(&self, key: Key) -> u32 {
        match key {
            Key::Cov(k) => self.keys[k.index()],
            Key::Move(m) => self.moves[usize::from(m.0)],
            Key::Leaf(mon, i) => self.leaves[mon.index()][usize::from(i)],
        }
    }

    /// Adds another game's counts (saturating).
    pub fn merge(&mut self, other: &Coverage) {
        for (a, b) in self.keys.iter_mut().zip(&other.keys) {
            *a = a.saturating_add(*b);
        }
        for (a, b) in self.moves.iter_mut().zip(&other.moves) {
            *a = a.saturating_add(*b);
        }
        for (ra, rb) in self.leaves.iter_mut().zip(&other.leaves) {
            for (a, b) in ra.iter_mut().zip(rb) {
                *a = a.saturating_add(*b);
            }
        }
    }

    /// Zeroes every counter (for a `Game` reused across episodes).
    pub fn clear(&mut self) {
        *self = Coverage::new();
    }

    /// Every key counted at least once, with its count: keys in [`Cov`] order, then moves in
    /// `MOVES` order, then leaves by monster id and index.
    pub fn hits(&self) -> impl Iterator<Item = (Key, u32)> + '_ {
        let keys = Cov::ALL
            .into_iter()
            .map(|k| (Key::Cov(k), self.keys[k.index()]));
        let moves = (0..MOVES.len()).map(|i| (Key::Move(MoveId(i as u16)), self.moves[i]));
        let leaves = MonsterId::ALL.into_iter().flat_map(move |mon| {
            (0..LEAF_SLOTS).map(move |i| (Key::Leaf(mon, i as u8), self.leaves[mon.index()][i]))
        });
        keys.chain(moves).chain(leaves).filter(|&(_, n)| n > 0)
    }

    pub fn is_empty(&self) -> bool {
        self.hits().next().is_none()
    }

    /// The keys of `must` never counted, in `must`'s order.
    pub fn missing(&self, must: impl IntoIterator<Item = Key>) -> Vec<Key> {
        must.into_iter().filter(|&k| self.count(k) == 0).collect()
    }

    /// The export for the lockstep adapter: an object from each counted key's [`Key::name`] to
    /// its count (keys never counted are left out). Merging two exports is adding counts per
    /// name.
    pub fn to_json(&self) -> Value {
        Value::obj(
            self.hits()
                .map(|(k, n)| (k.name(), Value::Int(i64::from(n)))),
        )
    }
}

/// Only the counted keys (the arrays are mostly zeros).
impl fmt::Debug for Coverage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.hits().map(|(k, n)| (k.name(), n)))
            .finish()
    }
}

/// Counts the decision-state keys (`obs` in plan §3) at an exposed decision or the terminal.
/// `settle::run_until_decision` calls it once per decision it returns; it does not allocate (the
/// legal list goes through `g.scratch`) and changes nothing but `g.coverage` (the scratch buffer
/// is left empty, as it was found). Without the `coverage` feature it does nothing.
///
/// - At a COMBAT_TURN: `SingleLegalEnd` (the legal list is exactly `[end]`),
///   `EntangledBlocksAttack` (Entangled on the player and an attack in hand),
///   `FrailWithBlockCardInHand` (Frail on the player and a hand card with `baseBlock > 0`),
///   `StrAndWeakOnPlayer` (Strength and Weak both on the player).
/// - At a TERMINAL: `TemplateHeldByQueuedActionAtDeath` (DEATH with a
///   `MakeTempCardInDiscardAction` still queued, which alone holds its template card),
///   `EffectPendingAtTerminal` (any logic effect in the four lists).
#[inline]
pub fn observe_decision(g: &mut Game, d: &Decision) {
    #[cfg(feature = "coverage")]
    observe(g, d);
    #[cfg(not(feature = "coverage"))]
    let _ = (g, d);
}

#[cfg(feature = "coverage")]
fn observe(g: &mut Game, d: &Decision) {
    use crate::actions::Action;
    use crate::creature::{Creature, has_power};
    use crate::game::Outcome;
    use crate::generated::enums::CardType;
    use crate::generated::ids::PowerId;
    use crate::input::{Input, legal_inputs_into};

    match d {
        Decision::CombatTurn => {
            let mut legal = std::mem::take(&mut g.scratch.inputs);
            legal_inputs_into(g, &mut legal);
            let single_end = legal.len() == 1 && legal[0] == Input::End;
            legal.clear();
            g.scratch.inputs = legal;
            if single_end {
                g.coverage.hit(Cov::SingleLegalEnd);
            }
            let p = Creature::Player;
            let in_hand = |g: &Game, f: &dyn Fn(&crate::cards::Card) -> bool| {
                g.player.hand.iter().any(|&c| f(&g.cards[c]))
            };
            if has_power(g, p, PowerId::Entangled)
                && in_hand(g, &|c| c.card_type() == CardType::Attack)
            {
                g.coverage.hit(Cov::EntangledBlocksAttack);
            }
            if has_power(g, p, PowerId::Frail) && in_hand(g, &|c| c.base_block > 0) {
                g.coverage.hit(Cov::FrailWithBlockCardInHand);
            }
            if has_power(g, p, PowerId::Strength) && has_power(g, p, PowerId::Weakened) {
                g.coverage.hit(Cov::StrAndWeakOnPlayer);
            }
        }
        Decision::Terminal(outcome) => {
            let make_temp = |a: &Action| matches!(a, Action::MakeTempCardInDiscard(_));
            if *outcome == Outcome::Death && g.am.actions.iter().any(make_temp) {
                g.coverage.hit(Cov::TemplateHeldByQueuedActionAtDeath);
            }
            if !g.fx.is_empty() {
                g.coverage.hit(Cov::EffectPendingAtTerminal);
            }
        }
        Decision::Shop => {
            use crate::generated::enums::CurrentScreen;
            let s = &g.ui.shop_screen;
            if g.ui.screen == CurrentScreen::Shop
                && s.relics
                    .iter()
                    .any(|r| !r.is_purchased && crate::shop::shop_screen::never_bought(r.relic.id))
            {
                g.coverage.hit(Cov::ShopOffersPrismaticShard);
            }
        }
        // No select-screen keys: new `Cov` keys wait for the tooling freeze's coverage report.
        Decision::HandSelect
        | Decision::GridSelect
        | Decision::CardChoice
        | Decision::Neow
        | Decision::Map
        | Decision::Event
        | Decision::MatchGame
        | Decision::CombatReward
        | Decision::CardReward
        | Decision::BossRelic
        | Decision::Campfire
        | Decision::DeckSelect
        | Decision::Chest
        | Decision::Error(_) => {}
    }
}

/// `cov!(g, Cov::X)`: counts a [`Cov`] key on an event path (`g: &mut Game`). Allowed only where
/// `hand_dmg`, the action mask and the legal-list computation never reach (Decision 16). Without
/// the `coverage` feature it evaluates nothing (the key expression is only type-checked).
#[macro_export]
macro_rules! cov {
    ($g:expr, $key:expr) => {{
        #[cfg(feature = "coverage")]
        {
            // A script run hypothetically reaches nothing (`crate::move_dist`).
            if !$g.probe.on {
                $g.coverage.hit($key);
            }
        }
        #[cfg(not(feature = "coverage"))]
        {
            if false {
                let _: $crate::coverage::Cov = $key;
            }
        }
    }};
}

/// `cov_move!(g, monster_id, move_byte)`: counts the move a monster executes (in
/// `monsters::take_turn`). Without the `coverage` feature it evaluates nothing.
#[macro_export]
macro_rules! cov_move {
    ($g:expr, $monster:expr, $byte:expr) => {{
        #[cfg(feature = "coverage")]
        {
            $g.coverage.hit_move_byte($monster, $byte);
        }
        #[cfg(not(feature = "coverage"))]
        {
            if false {
                let _: ($crate::generated::ids::MonsterId, i8) = ($monster, $byte);
            }
        }
    }};
}

/// `cov_leaf!(g, MonsterId::X, leaf)`: counts getMove leaf `leaf` (an index into the monster
/// file's `AI_LEAVES`). Debug builds check that the class declares that many leaves. Without the
/// `coverage` feature it evaluates nothing.
#[macro_export]
macro_rules! cov_leaf {
    ($g:expr, $monster:expr, $leaf:expr) => {{
        #[cfg(feature = "coverage")]
        {
            let (monster, leaf): ($crate::generated::ids::MonsterId, usize) = ($monster, $leaf);
            debug_assert!(
                leaf < $crate::monsters::ai_leaves(monster).len(),
                "cov_leaf!: {monster:?} declares no AI_LEAVES entry {leaf}"
            );
            // A script run hypothetically reaches nothing (`crate::move_dist`).
            if !$g.probe.on {
                $g.coverage.hit_leaf(monster, leaf);
            }
        }
        #[cfg(not(feature = "coverage"))]
        {
            if false {
                let _: ($crate::generated::ids::MonsterId, usize) = ($monster, $leaf);
            }
        }
    }};
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::M1_NEW_MONSTERS;

    /// Plan §3's table: 55 keys, 45 R, 2 F, 8 U; the set memberships and sites below. Since
    /// R-FX's turn-start release (2026-10-01) `ShowCardMovedBeforeRelease` is F (it was R): 44 R,
    /// 3 F, 8 U. Since 2026-10-07 R-SHARD's `ShopOffersPrismaticShard` (U, obs, x) is the 56th.
    /// Since 2026-10-11 R-FX's end-of-turn draw release adds the F key
    /// `DeferredReleasedAtEndOfTurnDraw`.
    #[test]
    fn the_table_is_plan_section_3() {
        // 56 until the final act's seven U keys (2026-10-07); 63 until the end-of-turn draw
        // release's key (2026-10-11).
        assert_eq!(N_COV, 64);
        let count = |s: Status| Cov::ALL.iter().filter(|k| k.status() == s).count();
        assert_eq!(
            (count(Status::R), count(Status::F), count(Status::U)),
            (44, 4, 16)
        );
        assert_eq!(
            Cov::ALL
                .iter()
                .filter(|k| k.status() == Status::F)
                .collect::<Vec<_>>(),
            [
                &Cov::CurlUpExactLethalNonLast,
                &Cov::ShowCardMovedBeforeRelease,
                &Cov::DiscardSoulHitsHandCard,
                &Cov::DeferredReleasedAtEndOfTurnDraw
            ]
        );
        let obs: Vec<Cov> = Cov::ALL
            .into_iter()
            .filter(|k| k.site() == Site::Obs)
            .collect();
        assert_eq!(
            obs,
            [
                Cov::EntangledBlocksAttack,
                Cov::SingleLegalEnd,
                Cov::TemplateHeldByQueuedActionAtDeath,
                Cov::FrailWithBlockCardInHand,
                Cov::EffectPendingAtTerminal,
                Cov::StrAndWeakOnPlayer,
                Cov::ShopOffersPrismaticShard,
            ]
        );
        for k in [
            Cov::SingleLegalEnd,
            Cov::GroupDeathMidFight,
            Cov::LastKillBusyQueue,
        ] {
            assert_eq!(k.sets(), Sets::ALL, "{k:?}");
        }
        assert_eq!(Cov::ArtifactNegatedFrail.sets(), Sets::X);
        assert_eq!(
            Cov::DebuffStackedAfterClear.sets(),
            Sets::TL.with(Sets::TS).with(Sets::TB)
        );
        assert_eq!(Cov::PowerSortMovedNewPower.sets(), Sets::TS.with(Sets::TB));
        assert_eq!(Cov::VulnOnPlayerReduced.sets(), Sets::TL.with(Sets::TS));
        // Every key is in at least one membership set.
        for k in Cov::ALL {
            assert_ne!(k.sets(), Sets::EMPTY, "{k:?}");
        }
    }

    #[test]
    fn names_round_trip() {
        for (i, k) in Cov::ALL.into_iter().enumerate() {
            assert_eq!(k.index(), i);
            assert_eq!(Cov::from_name(k.name()), Some(k));
            assert_eq!(Key::from_name(&Key::Cov(k).name()), Some(Key::Cov(k)));
            assert!(!k.name().contains(':'));
        }
        for i in 0..MOVES.len() {
            let key = Key::Move(MoveId(i as u16));
            assert_eq!(Key::from_name(&key.name()), Some(key), "{}", key.name());
        }
        for mon in MonsterId::ALL {
            assert!(!mon.java_id().contains(':'), "{mon:?}");
            for i in 0..LEAF_SLOTS {
                let key = Key::Leaf(mon, i as u8);
                assert_eq!(Key::from_name(&key.name()), Some(key), "{}", key.name());
            }
        }
        assert_eq!(
            Key::Move(MoveId::of(MonsterId::JawWorm, 1).unwrap()).name(),
            "move:JawWorm:CHOMP"
        );
        assert_eq!(Key::from_name("leaf:JawWorm:#16"), None);
        assert_eq!(Key::from_name("move:JawWorm:NOPE"), None);
        assert_eq!(Key::from_name("Nope"), None);
        for s in CovSet::ALL {
            assert_eq!(CovSet::from_name(s.name()), Some(s));
        }
    }

    #[test]
    fn must_hit_takes_the_r_keys_of_a_set() {
        for set in [CovSet::Tl, CovSet::Ts, CovSet::Tb, CovSet::X] {
            let keys: Vec<Key> = must_hit(set).collect();
            let want: Vec<Key> = Cov::ALL
                .into_iter()
                .filter(|k| k.status() == Status::R && k.sets().contains(set))
                .map(Key::Cov)
                .collect();
            assert_eq!(keys, want, "{set:?}");
            assert!(keys.contains(&Key::Cov(Cov::SingleLegalEnd)));
        }
        let tl: Vec<Key> = must_hit(CovSet::Tl).collect();
        assert!(tl.contains(&Key::Cov(Cov::DebuffStackedWhileJustApplied)));
        assert!(!tl.contains(&Key::Cov(Cov::CurlUpExactLethalNonLast))); // F
        assert!(!tl.contains(&Key::Cov(Cov::CurlUpZeroDamage))); // U
        assert!(!tl.contains(&Key::Cov(Cov::ArtifactNegatedWeak))); // ts only
        let x: Vec<Key> = must_hit(CovSet::X).collect();
        assert!(x.contains(&Key::Cov(Cov::ArtifactNegatedFrail)));
        assert!(x.contains(&Key::Cov(Cov::WildlifeWeak2)));
    }

    /// `m1`: every R key, then the 19 move constants of the 9 new classes, then their leaves.
    #[test]
    fn must_hit_m1_adds_the_new_classes_moves_and_leaves() {
        let m1: Vec<Key> = must_hit(CovSet::M1).collect();
        let r = Cov::ALL.iter().filter(|k| k.status() == Status::R).count();
        assert!(
            m1[..r]
                .iter()
                .all(|k| matches!(k, Key::Cov(c) if c.status() == Status::R))
        );
        let moves: Vec<Key> = m1
            .iter()
            .copied()
            .filter(|k| matches!(k, Key::Move(_)))
            .collect();
        assert_eq!(moves.len(), 19);
        for k in &moves {
            let Key::Move(m) = k else { unreachable!() };
            assert!(M1_NEW_MONSTERS.contains(&m.def().monster), "{}", k.name());
        }
        for mon in M1_NEW_MONSTERS {
            assert!(
                moves
                    .iter()
                    .any(|k| matches!(k, Key::Move(m) if m.def().monster == mon))
            );
        }
        let leaves = m1.iter().filter(|k| matches!(k, Key::Leaf(..))).count();
        let declared: usize = M1_NEW_MONSTERS
            .iter()
            .map(|&id| crate::monsters::ai_leaves(id).len())
            .sum();
        assert_eq!(leaves, declared);
        assert_eq!(m1.len(), r + 19 + declared);
    }

    #[test]
    fn counters_merge_and_export() {
        let mut a = Coverage::new();
        assert!(a.is_empty());
        assert_eq!(a.to_json().to_canonical(), "{}");
        a.hit(Cov::SingleLegalEnd);
        a.hit(Cov::SingleLegalEnd);
        assert!(a.hit_move_byte(MonsterId::JawWorm, 1));
        assert!(!a.hit_move_byte(MonsterId::JawWorm, 42));
        a.hit_leaf(MonsterId::JawWorm, 3);
        let mut b = Coverage::default();
        b.hit(Cov::SingleLegalEnd);
        b.hit(Cov::WildlifeWeak2);
        b.merge(&a);
        assert_eq!(b.count(Key::Cov(Cov::SingleLegalEnd)), 3);
        assert_eq!(b.count(Key::Cov(Cov::WildlifeWeak2)), 1);
        assert_eq!(b.count(Key::Leaf(MonsterId::JawWorm, 3)), 1);
        assert_eq!(
            b.to_json().to_canonical(),
            r#"{"SingleLegalEnd":3,"WildlifeWeak2":1,"leaf:JawWorm:#3":1,"move:JawWorm:CHOMP":1}"#
        );
        assert_eq!(
            format!("{b:?}"),
            r#"{"SingleLegalEnd": 3, "WildlifeWeak2": 1, "move:JawWorm:CHOMP": 1, "leaf:JawWorm:#3": 1}"#
        );
        assert_eq!(
            b.missing([Key::Cov(Cov::SingleLegalEnd), Key::Cov(Cov::WildlifeWeak0)]),
            [Key::Cov(Cov::WildlifeWeak0)]
        );
        b.keys[Cov::WildlifeWeak2.index()] = u32::MAX;
        b.hit(Cov::WildlifeWeak2);
        assert_eq!(b.count(Key::Cov(Cov::WildlifeWeak2)), u32::MAX);
        b.clear();
        assert_eq!(b, Coverage::new());
    }

    /// The macros count with the feature; without it they evaluate nothing.
    #[test]
    fn macros_count_only_with_the_feature() {
        let mut g = Game::new(7);
        let mut evaluated = 0;
        cov!(g, {
            evaluated += 1;
            Cov::GroupDeathMidFight
        });
        cov_move!(g, MonsterId::JawWorm, {
            evaluated += 1;
            1
        });
        if COMPILED {
            assert_eq!(evaluated, 2);
        } else {
            assert_eq!(evaluated, 0);
        }
        #[cfg(feature = "coverage")]
        {
            assert_eq!(g.coverage.count(Key::Cov(Cov::GroupDeathMidFight)), 1);
            let chomp = MoveId::of(MonsterId::JawWorm, 1).unwrap();
            assert_eq!(g.coverage.count(Key::Move(chomp)), 1);
        }
        #[cfg(not(feature = "coverage"))]
        let _ = &mut g;
    }

    #[cfg(not(feature = "coverage"))]
    #[test]
    fn cov_leaf_evaluates_nothing_without_the_feature() {
        let mut g = Game::new(7);
        let mut evaluated = 0;
        cov_leaf!(g, MonsterId::JawWorm, {
            evaluated += 1;
            0
        });
        assert_eq!(evaluated, 0);
        let _ = &mut g;
    }

    /// No M0 class declares `AI_LEAVES`, so a leaf of one is a porting mistake.
    #[cfg(all(feature = "coverage", debug_assertions))]
    #[test]
    #[should_panic(expected = "declares no AI_LEAVES entry")]
    fn cov_leaf_checks_the_declared_leaves() {
        let mut g = Game::new(7);
        cov_leaf!(g, MonsterId::JawWorm, 0);
    }

    /// Every class of `M1_NEW_MONSTERS` declares its leaves through `monsters::ai_leaves`, within
    /// the fixed per-class slots.
    #[test]
    fn declared_leaves_fit_their_slots() {
        for id in MonsterId::ALL {
            assert!(crate::monsters::ai_leaves(id).len() <= LEAF_SLOTS, "{id:?}");
        }
    }

    /// The `obs` keys at hand-made decision states (S0a-1 item 12).
    #[cfg(feature = "coverage")]
    #[test]
    fn observe_decision_counts_the_obs_keys() {
        use crate::actions::Action;
        use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
        use crate::cards::abstract_card::make_copy;
        use crate::creature::Creature;
        use crate::game::Outcome;
        use crate::generated::ids::{CardId, EncounterId};
        use crate::powers::{entangle_power, frail_power, strength_power, weak_power};
        use crate::spec::{CombatSpec, start_combat};
        use crate::trace::TraceOpts;
        use crate::vfx::Effect;

        let start = || {
            let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            assert_eq!(
                crate::settle::run_until_decision(&mut g),
                Decision::CombatTurn
            );
            g.coverage.clear();
            g
        };
        let only = |g: &Game, keys: &[Cov]| {
            for k in Cov::ALL {
                let n = g.coverage.count(Key::Cov(k));
                assert_eq!(n, u32::from(keys.contains(&k)), "{k:?}");
            }
            assert!(g.scratch.inputs.is_empty() && g.scratch.inputs.capacity() >= 128);
        };
        let give = |g: &mut Game, p: crate::powers::Power| {
            let r = g.powers.alloc(p);
            g.player.c.powers.push(r);
        };
        let to_hand = |g: &mut Game, id: CardId| {
            let c = make_copy(id, &mut g.ids);
            let c = g.cards.push(c);
            g.player.hand.push(c);
        };

        // A plain turn-1 decision: none.
        let mut g = start();
        observe_decision(&mut g, &Decision::CombatTurn);
        only(&g, &[]);
        observe_decision(&mut g, &Decision::Error(crate::game::EngineError::PassCap));
        only(&g, &[]);

        // No energy: every starter card costs at least 1, so END is the only input.
        let mut g = start();
        g.player.energy = 0;
        observe_decision(&mut g, &Decision::CombatTurn);
        only(&g, &[Cov::SingleLegalEnd]);

        // Entangled with an attack in hand; Frail with a block card in hand; Strength and Weak.
        let mut g = start();
        to_hand(&mut g, CardId::StrikeR);
        to_hand(&mut g, CardId::DefendR);
        give(&mut g, entangle_power::new(Creature::Player));
        give(&mut g, frail_power::new(Creature::Player, 1, true));
        give(&mut g, strength_power::new(Creature::Player, 2));
        give(&mut g, weak_power::new(Creature::Player, 1, true));
        observe_decision(&mut g, &Decision::CombatTurn);
        only(
            &g,
            &[
                Cov::EntangledBlocksAttack,
                Cov::FrailWithBlockCardInHand,
                Cov::StrAndWeakOnPlayer,
            ],
        );

        // Terminals: DEATH with a MakeTemp queued, and a logic effect pending.
        let mut g = start();
        let t = make_copy(CardId::Slimed, &mut g.ids);
        let t = g.cards.push(t);
        let a = MakeTempCardInDiscardAction::new(t, 1);
        g.am.actions.push_back(Action::MakeTempCardInDiscard(a));
        observe_decision(&mut g, &Decision::Terminal(Outcome::CombatWon));
        only(&g, &[]);
        observe_decision(&mut g, &Decision::Terminal(Outcome::Death));
        only(&g, &[Cov::TemplateHeldByQueuedActionAtDeath]);
        let mut g = start();
        g.fx.list.push(Effect::BattleStart);
        observe_decision(&mut g, &Decision::Terminal(Outcome::CombatWon));
        only(&g, &[Cov::EffectPendingAtTerminal]);
    }

    /// `LastKillBusyQueue` counts a `clearPostCombatActions` that finds actions still queued,
    /// and only that one.
    #[cfg(feature = "coverage")]
    #[test]
    fn last_kill_busy_queue_needs_a_queued_action() {
        use crate::actions::Action;
        use crate::actions::cosmetic::CosmeticClass;
        use crate::actions::game_action_manager::clear_post_combat_actions;

        let mut g = Game::new(7);
        assert!(g.am.actions.is_empty());
        clear_post_combat_actions(&mut g);
        assert_eq!(g.coverage.count(Key::Cov(Cov::LastKillBusyQueue)), 0);
        g.am.actions.push_back(Action::cosmetic(CosmeticClass::Vfx));
        clear_post_combat_actions(&mut g);
        assert_eq!(g.coverage.count(Key::Cov(Cov::LastKillBusyQueue)), 1);
    }

    /// Random play over the M0 encounters reaches the M0-reachable keys whose sites S0a-1 placed
    /// (a single END, a death mid-fight, a last kill with actions still queued) and every move of
    /// the M0 classes, and no key that needs M1 content. A death mid-fight is one that leaves a
    /// monster standing, so the won single-monster combats never count it.
    #[cfg(feature = "coverage")]
    #[test]
    fn m0_play_hits_the_m0_keys_only() {
        use crate::game::Outcome;
        use crate::generated::ids::EncounterId;
        use crate::rng::JavaUtilRandom;
        use crate::spec::CombatSpec;

        let mut total = Coverage::new();
        let mut single = Coverage::new();
        let mut single_wins = 0;
        let mut policy = JavaUtilRandom::new(11);
        let encounters = [
            EncounterId::Cultist,
            EncounterId::JawWorm,
            EncounterId::Cultists3,
            EncounterId::JawWormHorde,
        ];
        for i in 0..200i64 {
            let spec = CombatSpec::ironclad_starter(i, encounters[i as usize % 4]);
            let mut e = crate::Episode::scenario(&spec).unwrap();
            while !e.is_over() {
                let legal = &e.last().legal;
                // Mostly plays: END with probability 1/8 while a play is legal.
                let plays = legal.iter().filter(|s| s.starts_with("play")).count();
                let pick = if plays == 0 || policy.next_int_bounded(8) == 0 {
                    "end".to_string()
                } else {
                    let k = policy.next_int_bounded(plays as i32) as usize;
                    legal
                        .iter()
                        .filter(|s| s.starts_with("play"))
                        .nth(k)
                        .unwrap()
                        .clone()
                };
                e.act(&pick).unwrap();
            }
            total.merge(&e.game.coverage);
            if matches!(spec.encounter, EncounterId::Cultist | EncounterId::JawWorm) {
                single.merge(&e.game.coverage);
                single_wins += usize::from(e.last().outcome == Some(Outcome::CombatWon));
            }
        }
        assert!(single_wins > 0);
        assert_eq!(single.count(Key::Cov(Cov::GroupDeathMidFight)), 0);
        for k in [
            Cov::SingleLegalEnd,
            Cov::GroupDeathMidFight,
            Cov::LastKillBusyQueue,
        ] {
            assert!(total.count(Key::Cov(k)) > 0, "{k:?}: {total:?}");
        }
        for (mon, n) in [(MonsterId::Cultist, 2), (MonsterId::JawWorm, 3)] {
            let moves: Vec<MoveId> = (0..MOVES.len())
                .map(|i| MoveId(i as u16))
                .filter(|m| m.def().monster == mon)
                .collect();
            assert_eq!(moves.len(), n);
            for m in moves {
                assert!(total.count(Key::Move(m)) > 0, "{}", Key::Move(m).name());
            }
        }
        // Keys that need Weak, Frail, Entangled or Vulnerable on the player, or a status card.
        for k in [
            Cov::WeakJustAppliedCleared,
            Cov::WeakReduced,
            Cov::WeakRemovedViaReduce,
            Cov::VulnMonsterSourcedOnPlayer,
            Cov::VulnOnPlayerCleared,
            Cov::VulnOnPlayerReduced,
            Cov::VulnOnPlayerRemovedViaReduce,
            Cov::DebuffRemoveAtAmount0,
            Cov::EntangledBlocksAttack,
            Cov::FrailWithBlockCardInHand,
            Cov::StrAndWeakOnPlayer,
            Cov::SlimedCreated,
            Cov::ShowCardReleased,
            Cov::SlimedPlayed,
            Cov::CardExhaustedOnUse,
            Cov::ReshuffleWithStatus,
            Cov::TemplateHeldByQueuedActionAtDeath,
            Cov::EffectPendingAtTerminal,
        ] {
            assert_eq!(total.count(Key::Cov(k)), 0, "{k:?}");
        }
    }
}
