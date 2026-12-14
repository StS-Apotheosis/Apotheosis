//! Java: com/megacrit/cardcrawl/monsters/AbstractMonster.java (the per-instance fields) and
//! com/megacrit/cardcrawl/monsters/MonsterGroup.java (the list) — monsters by stable
//! [`MonRef`], never by list index (DESIGN §2.3). Behaviour: [`abstract_monster`],
//! [`monster_group`], the class trait ([`MonsterClass`]: the overridable `AbstractMonster`
//! methods, whose defaults are the ported base bodies), one dispatcher per method, and the
//! per-class files under [`exordium`].
//!
//! **Adding a class** is its file (`impl MonsterClass for …`), its `pub mod` line in its
//! directory's `mod.rs` and its line in [`monster_classes!`]'s list below; the list derives
//! everything else (the [`MonsterAi`] variant, [`is_implemented`], every dispatcher's arm, the
//! declared fields and their dump, [`ai_leaves`] and [`move_consts`]).

pub mod abstract_monster;
pub mod beyond;
pub mod city;
pub mod ending;
pub mod exordium;
pub mod monster_group;
pub mod monster_info;
pub mod move_effects;

use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{ClassInfo, JavaFields, NoFields};
use crate::canonical::json::Value;
use crate::cards::damage_info::DamageInfo;
use crate::cov_move;
use crate::creature::CreatureCore;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::MonsterId;

/// A monster's spawn ordinal in this episode (the numbering continues across combats); never
/// reused, never a list index. A stale ref from an earlier combat panics in [`MonsterGroup::get`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct MonRef(pub u16);

/// `EnemyMoveInfo` (J:monsters/EnemyMoveInfo.java): what `setMove` records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnemyMoveInfo {
    pub next_move: i8,
    pub intent: Intent,
    pub base_damage: i32,
    pub multiplier: i32,
    pub is_multi_damage: bool,
}

/// One `AbstractMonster` object (J:monsters/AbstractMonster.java:63-110).
#[derive(Debug, PartialEq)]
pub struct Monster {
    pub r: MonRef,
    pub id: MonsterId,
    pub c: CreatureCore,
    pub ty: EnemyType,
    pub escaped: bool,
    pub escape_next: bool,
    pub cannot_escape: bool,
    /// The private `move` (null until the first `setMove`).
    pub move_: Option<EnemyMoveInfo>,
    pub next_move: i8,
    pub intent: Intent,
    pub intent_dmg: i32,
    pub intent_base_dmg: i32,
    pub intent_multi_amt: i32,
    pub is_multi_dmg: bool,
    /// Every move passed to `setMove` (except -1).
    pub move_history: Vec<i8>,
    /// `damage`: the monster's `DamageInfo` objects, read by index by its actions.
    pub damage: Vec<DamageInfo>,
    pub ai: MonsterAi,
    /// Not Java: what a player has seen this monster do (DESIGN §7.4 `know.moves`).
    pub know: MonsterKnow,
}

crate::clone_fields!(Monster {
    r,
    id,
    c,
    ty,
    escaped,
    escape_next,
    cannot_escape,
    move_,
    next_move,
    intent,
    intent_dmg,
    intent_base_dmg,
    intent_multi_amt,
    is_multi_dmg,
    move_history,
    damage,
    ai,
    know,
});

/// Public knowledge about a monster that the RL observation reads (DESIGN §7.4, the
/// `know.moves` tracker): the moves it has executed, recorded at `takeTurn`. **Not a Java
/// field:** game logic never reads it, and it is never dumped or compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonsterKnow {
    /// The `nextMove` bytes of the last three `takeTurn` calls, most recent first; -1 = none.
    pub last_moves: [i8; 3],
    /// `takeTurn` calls so far.
    pub turns_taken: u32,
    /// The HP (`currentHealth`, shown on screen) the monster had when a `SuicideAction` killed
    /// it (a slime's split, an Exploder's explosion, a Transient's fade, a leader's minions),
    /// written by the action; -1 if none did. The env counts such a death as neither a kill nor
    /// damage dealt (`sts_env::sts::monster_deltas`).
    pub suicide_hp: i32,
    /// Hits that cost the monster HP, by damage type (`game::damage_kind`: normal, thorns, HP
    /// loss); the preview's HP token counts them (`sts_env::preview`; `game::Tally::player_hits`
    /// is the player's).
    pub hits: [u16; 3],
    /// The player has seen the base damage this monster rolled at construction
    /// ([`MonsterClass::rolled_damage`]: a Louse's bite, a Darkling's Nip): what was on screen
    /// determined it. Set where the number of that attack's intent is computed while the
    /// intent is on screen (`abstract_monster::intent_drawn`: the monster neither dying, dead
    /// nor escaping, in combat, the player alive, no Runic Dome; `applyPowers` runs for a dead
    /// monster too, whose intent shows nothing) and the number tells the base, which is when
    /// every value of the roll's range would display another number
    /// (`abstract_monster::rolled_shown`, `rolled_told_by_screen`: not
    /// under the player's Intangible, which shows 1 for every base, nor where Weak's or a
    /// stance's rounding maps two bases to one number); and where the monster executes the
    /// attack and the hit tells the base ([`take_turn`], `abstract_monster::rolled_hit_tells`:
    /// the damage is another number for every base and nothing flattens what the player sees
    /// of it, so not under Intangible, and not with Buffer, Torii or Tungsten Rod unless the
    /// player's block takes the whole hit). When in doubt it stays false: a function of the
    /// public state alone, never of the amount. Until it is set the number is in the monster's
    /// fields and in no picture: the env's `intents` table shows the midpoint of the roll's
    /// range in its place (`sts_env::sts::intents`), and a determinized world draws the amount
    /// again (`crate::determinize::unseen_roll`). A fight read without its hints
    /// (`canonical::load`) claims nothing of the past: seen only where the loaded screen tells
    /// the base (the same rule, asked once). Always false for a class that rolls none.
    pub rolled_seen: bool,
}

impl MonsterKnow {
    pub const NEW: MonsterKnow = MonsterKnow {
        last_moves: [-1; 3],
        turns_taken: 0,
        suicide_hp: -1,
        hits: [0; 3],
        rolled_seen: false,
    };

    fn record(&mut self, mv: i8) {
        self.last_moves = [mv, self.last_moves[0], self.last_moves[1]];
        self.turns_taken += 1;
    }
}

/// **Not Java:** a base damage a class rolls per monster in its constructor (on `monsterHpRng`)
/// and shows only through the intent or the hit of one move
/// ([`MonsterClass::rolled_damage`]). The player knows the class's range, not the roll, until
/// [`MonsterKnow::rolled_seen`]. Read by the env's observation and by the determinizer (which
/// draws an unseen amount again, `crate::determinize::unseen_roll`), never by game logic. The
/// amount sits in the class's own field ([`MonsterClass::rolled_field`]), in the base of the
/// monster's `damage[slot]`, in the base damage of every move of byte `mv` the script set (the
/// held move, the outcomes of a belief) and in the intent's copies of such a move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RolledDamage {
    /// The move whose base damage is the rolled amount.
    pub mv: i8,
    /// The roll's range at the run's ascension, both ends included: the constructor draws
    /// `monsterHpRng.random(lo, hi)`, uniform on it (`lo + nextInt(hi - lo + 1)`,
    /// J:random/Random.java:53-56).
    pub lo: i32,
    pub hi: i32,
    /// The index of the move's `DamageInfo` in the monster's `damage` list.
    pub slot: usize,
}

impl RolledDamage {
    /// The range's midpoint, rounded half up: what the env shows for an unseen amount.
    pub fn midpoint(&self) -> i32 {
        (self.lo + self.hi + 1).div_euclid(2)
    }

    /// How many values the range holds (at most 8: a candidate set is a `u8` of bits, bit `i`
    /// the value `lo + i`).
    pub fn values(&self) -> u32 {
        (self.hi - self.lo + 1) as u32
    }
}

/// The heap parts of a monster object: its `moveHistory`, `damage` and `powers` lists, empty,
/// with their capacity. [`MonsterGroup::reserve_spawns`] builds them on the reset path for the
/// monsters a combat can spawn, so a spawn (a split's children) takes them instead of
/// allocating on the decision path (DESIGN §11).
#[derive(Debug, PartialEq)]
pub struct MonsterBufs {
    move_history: Vec<i8>,
    damage: Vec<DamageInfo>,
    powers: Vec<crate::powers::PowerRef>,
}

crate::clone_fields!(MonsterBufs {
    move_history,
    damage,
    powers,
});

impl MonsterBufs {
    /// The allocations [`MonsterBufs::new`] makes (its three lists). A spawn past the sets the
    /// reset path reserved ([`MonsterGroup::reserve_spawns`]) builds a new set on the decision
    /// path; the allocation gates count those apart ([`MonsterGroup::unreserved_spawns_since`])
    /// only for a group that [`MonsterGroup::holds_unbounded_respawner`] (Gremlin Leader's
    /// second Rally on), and fail on any other.
    pub const ALLOCATIONS: u64 = 3;

    pub fn new() -> MonsterBufs {
        MonsterBufs {
            // One entry per rollMove: grows by amortised doubling past this. 128 keeps a
            // five-monster group (Lots of Slimes) within tests/it/alloc.rs's long-combat growth
            // bound (grow * 50 <= decisions): 16 cost five doublings per monster by turn 300.
            move_history: Vec::with_capacity(128),
            damage: Vec::with_capacity(4),
            powers: Vec::with_capacity(8),
        }
    }
}

impl Default for MonsterBufs {
    fn default() -> Self {
        Self::new()
    }
}

impl Monster {
    /// The `AbstractMonster` constructor's logic (J:monsters/AbstractMonster.java:116-153), with
    /// `bufs` as the object's lists. `offset_x` feeds `drawX = Settings.WIDTH * 0.75F + offsetX *
    /// Settings.xScale`.
    pub fn base(
        bufs: MonsterBufs,
        r: MonRef,
        id: MonsterId,
        max_health: i32,
        offset_x: f32,
        ai: MonsterAi,
    ) -> Monster {
        use crate::generated::ui_consts::{WIDTH, X_SCALE};
        let MonsterBufs {
            move_history,
            damage,
            powers,
        } = bufs;
        debug_assert!(move_history.is_empty() && damage.is_empty());
        let mut c = CreatureCore::with_powers(false, powers);
        c.max_hp = max_health;
        // :123-130 Endless blight, MonsterHunter mod: not in scope
        c.hp = c.max_hp;
        c.block = 0;
        c.draw_x = WIDTH as f32 * 0.75 + offset_x * X_SCALE;
        Monster {
            r,
            id,
            c,
            ty: EnemyType::Normal,
            escaped: false,
            escape_next: false,
            cannot_escape: false,
            move_: None,
            next_move: -1,
            intent: Intent::Debug,
            intent_dmg: -1,
            intent_base_dmg: -1,
            intent_multi_amt: 0,
            is_multi_dmg: false,
            move_history,
            damage,
            ai,
            know: MonsterKnow::NEW,
        }
    }

    /// `isDying && !isDead`: a death waiting for a release point (R-DEATH).
    pub fn pending_death(&self) -> bool {
        self.c.is_dying && !self.c.is_dead
    }

    /// `isEscaping && !escaped` (R-ESCAPE).
    pub fn pending_escape(&self) -> bool {
        self.c.is_escaping && !self.escaped
    }

    /// `isDeadOrEscaped()` on this monster.
    pub fn is_dead_or_escaped(&self) -> bool {
        self.c.is_dying || self.c.half_dead || self.c.is_escaping
    }
}

/// `room.monsters`: Java list order. Once `getEncounter` has returned the list never shrinks
/// (dead and escaped monsters stay); while it builds the group, Exordium Wildlife's candidates
/// that are not picked leave it again ([`MonsterGroup::discard_candidate`], M1 plan Decision 4).
/// A spawned monster joins it where `SpawnMonsterAction` inserts it ([`MonsterGroup::add_monster`]).
#[derive(Debug, Default, PartialEq)]
pub struct MonsterGroup {
    pub list: Vec<Monster>,
    /// Monster objects that exist but are not in the room's list: Java constructs a spawned
    /// monster as `SpawnMonsterAction`'s argument, and the action's `update()` adds it
    /// (J:actions/common/SpawnMonsterAction.java:35-74). Only a queued `SpawnMonsterAction`
    /// holds one ([`MonsterGroup::detach`], [`MonsterGroup::add_monster`]). [`MonsterGroup::get`]
    /// finds them; list positions and every loop over the group do not.
    pub pending: Vec<Monster>,
    /// The lists of the monsters this group can still spawn ([`MonsterGroup::reserve_spawns`]);
    /// [`MonsterGroup::push_new`] takes one for each monster object it builds. Not Java state.
    pub spare: Vec<MonsterBufs>,
    /// Not Java: under Runic Dome, what the player knows of each monster's current move
    /// ([`crate::move_dist::Belief`]). Empty in a game without Dome; game logic never reads it,
    /// and it is never dumped (the canonical state and its hash do not see it). It does take
    /// part in this struct's derived equality, like `spare`, and so does `hidden`: nothing
    /// compares two groups (a `Game` has no equality).
    pub beliefs: Vec<crate::move_dist::Belief>,
    /// Not Java: the group records beliefs: the player held Runic Dome when it was built
    /// (`crate::move_dist::reserve`, on the reset path; a state reader sets it for the state it
    /// read, `crate::move_dist::after_load`). The one thing the hooks of `set_move`, `roll_move`
    /// and `take_turn` test in a game without Dome; game logic never reads it otherwise, and it
    /// is never dumped.
    pub hidden: bool,
    /// The next spawn ordinal (kept when a new group replaces this one).
    pub next_ref: u16,
    /// Bumped whenever a monster group is built ([`MonsterGroup::begin_group`]): the canonical
    /// orphan registry's epoch.
    pub combat_epoch: u32,
}

crate::clone_fields!(MonsterGroup {
    list,
    pending,
    spare,
    beliefs,
    hidden,
    next_ref,
    combat_epoch,
});

impl MonsterGroup {
    pub fn alloc_ref(&mut self) -> MonRef {
        let r = MonRef(self.next_ref);
        self.next_ref += 1;
        r
    }

    /// Starts a new group (`getEncounter`'s `new MonsterGroup(...)`): the previous combat's
    /// monsters leave, `cap` monsters fit without reallocating, and the combat epoch advances,
    /// which resets the canonical orphan registry (canonical_state.md §5.4). Spawn ordinals
    /// continue, so a `MonRef` held across combats (Java's `monsterQueue` survives `am.clear()`)
    /// never names a monster of the new group. Room for 2 pending spawns (a large slime's split)
    /// is reserved here, on the reset path, so a split does not allocate `pending` on the decision
    /// path (DESIGN §11); [`MonsterGroup::reserve_spawns`] reserves the children's own lists once
    /// the group is built.
    pub fn begin_group(&mut self, cap: usize) {
        self.list.clear();
        self.list.reserve(cap);
        self.pending.clear();
        self.pending.reserve(2);
        self.beliefs.clear();
        self.hidden = false;
        self.combat_epoch = self.combat_epoch.wrapping_add(1);
    }

    /// The room object changes (`AbstractDungeon.setCurrMapNode`, J:dungeons/AbstractDungeon.java
    /// :671-694): the group belonged to the old room (`AbstractRoom.monsters`, J:rooms/
    /// AbstractRoom.java:70) and goes with it, and the new room's is null until a
    /// `MonsterRoom.onPlayerEntry` builds one (J:rooms/MonsterRoom.java:43-51; an event's combat
    /// does the same). The list empties (a non-combat room dumps `monsters: []`) and the epoch
    /// advances, so the canonical orphan registry starts over as the oracle's does when the
    /// room's group is another object (null included; canonical_state.md §5.4). Spawn ordinals
    /// continue, as in [`MonsterGroup::begin_group`]: a `MonRef` or `PowerRef` of the old group
    /// never names anything of the next.
    pub fn leave_room(&mut self) {
        self.begin_group(0);
    }

    /// Appends a new monster object (`AbstractMonster`'s constructor, [`Monster::base`]) and
    /// returns it for the class constructor to finish. Its lists are a spare set when the group
    /// has one ([`MonsterGroup::reserve_spawns`]), else new.
    pub fn push_new(
        &mut self,
        r: MonRef,
        id: MonsterId,
        max_health: i32,
        offset_x: f32,
        ai: MonsterAi,
    ) -> &mut Monster {
        let bufs = self.spare.pop().unwrap_or_default();
        self.list
            .push(Monster::base(bufs, r, id, max_health, offset_x, ai));
        self.list.last_mut().expect("just pushed")
    }

    /// Not Java (the determinizer's rebuild of a group an event built before its fight,
    /// `crate::events::rebuild_hidden_encounter`): every monster leaves the group, its lists
    /// emptied into the spare sets, so the rebuilt group takes them instead of allocating.
    pub fn recycle(&mut self) {
        while let Some(m) = self.list.pop() {
            let Monster {
                mut move_history,
                mut damage,
                c,
                ..
            } = m;
            let mut powers = c.powers;
            move_history.clear();
            damage.clear();
            powers.clear();
            self.spare.push(MonsterBufs {
                move_history,
                damage,
                powers,
            });
        }
        self.pending.clear();
        self.beliefs.clear();
    }

    /// Reserves, on the reset path (`getEncounter`, once the group is built), the lists of every
    /// monster the group's classes can spawn ([`spawn_tree`]) and the list room they take, so that
    /// a spawn does not allocate on the decision path (DESIGN §11). Lists the previous combat left
    /// spare are kept.
    pub fn reserve_spawns(&mut self) {
        let n: usize = self.list.iter().map(|m| spawn_tree(m.id)).sum();
        self.list.reserve(n);
        self.spare.reserve(n);
        while self.spare.len() < n {
            self.spare.push(MonsterBufs::new());
        }
    }

    /// Removes a monster constructed as a candidate and not picked (Exordium Wildlife's
    /// `bottomGet*Wildlife`, M1 plan Decision 4): only while `getEncounter` builds the group. Its
    /// ordinal stays burnt: ordinals are never reused and are not canonical.
    pub fn discard_candidate(&mut self, r: MonRef) {
        let i = self
            .position(r)
            .expect("discard_candidate: the candidate is not in the group");
        self.list.remove(i);
    }

    /// Moves a monster a class constructor just built (the list's last element) out of the list
    /// into [`MonsterGroup::pending`]: the constructor call of a `new SpawnMonsterAction(new X(…),
    /// …)` argument. The class constructors build into the list ([`MonsterGroup::push_new`]); Java
    /// builds this object outside it, and nothing reads the group in between.
    pub fn detach(&mut self, r: MonRef) {
        assert_eq!(
            self.list.last().map(|m| m.r),
            Some(r),
            "detach: not the monster just constructed"
        );
        let m = self.list.pop().expect("checked above");
        self.pending.push(m);
    }

    /// `MonsterGroup.addMonster(newIndex, m)` (J:monsters/MonsterGroup.java:25-31) for a pending
    /// monster: a negative index becomes 0, then `ArrayList.add(index, m)` (an index past the
    /// end throws in Java and panics here).
    pub fn add_monster(&mut self, new_index: i32, r: MonRef) {
        let i = self
            .pending
            .iter()
            .position(|m| m.r == r)
            .expect("add_monster: the monster is not pending");
        let m = self.pending.remove(i);
        let new_index = new_index.max(0) as usize;
        self.list.insert(new_index, m);
    }

    /// Whether `r` is a pending monster (built, not yet in the list).
    pub fn is_pending(&self, r: MonRef) -> bool {
        self.pending.iter().any(|m| m.r == r)
    }

    /// Not Java, for the allocation gates: the group's combat epoch, the monster objects it holds
    /// (listed and pending) and its spare list sets, to pass to
    /// [`MonsterGroup::unreserved_spawns_since`] later.
    pub fn spawn_marker(&self) -> (u32, usize, usize) {
        (
            self.combat_epoch,
            self.list.len() + self.pending.len(),
            self.spare.len(),
        )
    }

    /// Not Java, for the allocation gates: whether a listed monster's class spawns without bound
    /// ([`MonsterClass::respawns_without_bound`]), the one case whose spawns past the reserve the
    /// gates allow.
    pub fn holds_unbounded_respawner(&self) -> bool {
        self.list.iter().any(|m| respawns_without_bound(m.id))
    }

    /// Not Java, for the allocation gates: how many monster objects the group built since
    /// `marker` ([`MonsterGroup::spawn_marker`]) without a spare set of lists (each made
    /// [`MonsterBufs::ALLOCATIONS`] allocations); 0 if a new group was built since.
    pub fn unreserved_spawns_since(&self, marker: (u32, usize, usize)) -> usize {
        let (epoch, built, spare) = marker;
        if epoch != self.combat_epoch {
            return 0;
        }
        let now = self.list.len() + self.pending.len();
        now.saturating_sub(built).saturating_sub(spare)
    }

    /// The list position of `r`, if it is in the list.
    pub fn position(&self, r: MonRef) -> Option<usize> {
        self.list.iter().position(|m| m.r == r)
    }

    /// The monster object `r`: in the list, or pending.
    pub fn get(&self, r: MonRef) -> &Monster {
        match self.list.iter().find(|m| m.r == r) {
            Some(m) => m,
            None => self
                .pending
                .iter()
                .find(|m| m.r == r)
                .expect("MonRef not in the current monster group"),
        }
    }

    /// The monster object `r`, to write: in the list, or pending.
    pub fn get_mut(&mut self, r: MonRef) -> &mut Monster {
        match self.list.iter().position(|m| m.r == r) {
            Some(i) => &mut self.list[i],
            None => self
                .pending
                .iter_mut()
                .find(|m| m.r == r)
                .expect("MonRef not in the current monster group"),
        }
    }

    /// The monster at list position `i`, for index loops over the list (Java's for-each: the
    /// list never shrinks, and an insertion during the loop would throw in Java). Loops re-read
    /// the length and never collect the refs (no allocation on the decision path).
    pub fn ref_at(&self, i: usize) -> Option<MonRef> {
        self.list.get(i).map(|m| m.r)
    }
}

/// Implemented by [`monster_classes!`] for the classes of its list, so a class file without
/// its line there does not compile.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not in the list of `monster_classes!`",
    label = "add `MonsterId::… => module::{Self}` to the list in monsters/mod.rs",
    note = "registering a class is its `pub mod` line and its line in the family's list"
)]
pub trait Registered {}

/// One monster class: `AbstractMonster`'s overridable methods. Each default is the base body
/// (J:monsters/AbstractMonster.java); a class overrides what its Java class overrides. The
/// constructor and private helpers are free functions of the class's module.
pub trait MonsterClass: Registered {
    /// Content registration: whether the class and everything it creates (powers, cards,
    /// actions) is ported. An encounter is implemented iff every class it can construct is.
    const PORTED: bool;
    /// The class's private instance fields ([`java_fields!`](crate::java_fields)), or
    /// [`NoFields`].
    type Fields: JavaFields;
    /// The class's move constants by Java name (its `static final byte` fields); a test checks
    /// them against `generated::monsters::MOVES`.
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[];
    /// The A0 `getMove` leaves, in source order: the names behind `cov_leaf!`'s indices
    /// (`coverage::must_hit`).
    const AI_LEAVES: &'static [&'static str] = &[];

    /// `takeTurn()`.
    fn take_turn(g: &mut Game, m: MonRef);

    /// `getMove(num)`.
    fn get_move(g: &mut Game, m: MonRef, num: i32);

    /// `usePreBattleAction()`: the base is empty (:1132-1133).
    fn use_pre_battle_action(_g: &mut Game, _m: MonRef) {}

    /// `die()` → `die(true)`.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }

    /// `changeState(stateName)`: the base is empty (:1221-1222). The state names are the Java
    /// string literals (M1 plan Decision 5).
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)`.
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `deathReact()`: the base is empty (J:monsters/AbstractMonster.java:1080-1081). Its one
    /// caller is Bandit Bear's `die()`, on every other monster not dead or dying (J:monsters/
    /// city/BanditBear.java:121-130; wired with M5's scaffold pass for the Bandits' overrides).
    fn death_react(_g: &mut Game, _m: MonRef) {}

    /// **Not Java:** the classes of the monsters one object of this class can spawn over a combat
    /// (a large slime's split: its two medium slimes), one entry per spawned object. It sizes
    /// [`MonsterGroup::reserve_spawns`]; a class that spawns again and again (Reptomancer's
    /// daggers) lists one round. The engine's allocation gates (`tests/it/alloc.rs`, the env's
    /// `sts_alloc.rs`) fail when a spawn finds no spare lists, unless the group holds a class
    /// that [`MonsterClass::respawns_without_bound`].
    fn spawns() -> &'static [MonsterId] {
        &[]
    }

    /// **Not Java:** whether one object of this class can spawn without bound over a combat, its
    /// dead spawns staying listed (Gremlin Leader's Rally), so that no reserve on the reset path
    /// covers every fight: its spawns past [`MonsterClass::spawns`]'s round build their lists on
    /// the decision path, which the allocation gates count apart for a group that holds such a
    /// class ([`MonsterBufs::ALLOCATIONS`]). Every other class's spawns must fit its `spawns`.
    fn respawns_without_bound() -> bool {
        false
    }

    /// **Not Java:** the base damage this class rolls per monster in its constructor and shows
    /// only through one move's intent or hit, with the roll's range at the run's ascension
    /// ([`RolledDamage`]; the constructor draws from the same constants); `None` for a class
    /// whose base damages are functions of the ascension (every class but the two Louses and
    /// the Darkling).
    fn rolled_damage(_g: &Game) -> Option<RolledDamage> {
        None
    }

    /// **Not Java:** the field of the class that holds [`MonsterClass::rolled_damage`]'s amount
    /// (`biteDamage`, `nipDmg`); `None` for a class that rolls none.
    fn rolled_field(_f: &mut Self::Fields) -> Option<&mut i32> {
        None
    }

    /// **Not Java** ([`crate::move_dist`], "Auditing a class"): whether someone has read this
    /// class's `get_move`, every other place that sets its move and its `take_turn`, written the
    /// [`MonsterClass::script_after`] it needs, and its distribution tests pass. Until then the
    /// class's distributions are the defaults' (a roll after every turn), right or not.
    const MOVE_DIST_AUDITED: bool = false;

    /// **Not Java** ([`crate::move_dist`]): the class's move-setting code that follows the
    /// execution of move `a`, for a hypothetical run under a probe on the monster as it stands
    /// with `a` set: the changes `takeTurn(a)` makes to the AI fields the script reads, then
    /// what sets the next move. The default is the common turn, no change and a
    /// `RollMoveAction` ([`crate::move_dist::then_roll`]); a `takeTurn` that sets the next move
    /// itself sets it here the same way (with the same `aiRng` draw, if it draws), and a move
    /// with no successor (an escape, a split) sets nothing. It writes only its own monster and
    /// queues nothing.
    fn script_after(g: &mut Game, m: MonRef, _a: &EnemyMoveInfo) {
        crate::move_dist::then_roll(g, m);
    }
}

/// `AbstractMonster` itself: the base bodies, for a monster whose class is not in the list.
/// `takeTurn` and `getMove` are abstract in Java.
pub struct Base;

impl Registered for Base {}

impl MonsterClass for Base {
    const PORTED: bool = false;
    type Fields = NoFields;

    fn take_turn(g: &mut Game, m: MonRef) {
        unreachable!("takeTurn of unported monster {:?}", g.mons.get(m).id)
    }

    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        unreachable!("getMove of unported monster {:?}", g.mons.get(m).id)
    }
}

/// The list of monster classes, grouped by directory. From each line
/// `MonsterId::X => module::Class` it derives: a compile-time check that `module::ID` is
/// `MonsterId::X`; [`Registered`] for the class; the [`MonsterAi`]
/// variant `X` holding the class's fields, and the class's accessors `Class::f(g, m)` and
/// `Class::f_mut(g, m)`; the class's row in [`CLASSES`] (so its declared fields are in
/// `canonical_fields.json`) and its arms in [`is_implemented`], [`ai_leaves`], [`move_consts`],
/// [`dump_f`] and, through `monster_dispatch!`, in every dispatcher below.
macro_rules! monster_classes {
    ($( $dir:ident { $( MonsterId::$id:ident => $m:ident :: $t:ident ),* $(,)? } )*) => {
        monster_classes! { @emit ($) $( $( $id [$dir::$m::$t] ($dir::$m) )* )* }
    };
    (@emit ($d:tt) $( $id:ident [$t:ty] ($($seg:ident)::+) )*) => {
        $( const _: () = assert!(
            matches!($($seg)::+::ID, MonsterId::$id),
            concat!("the class list pairs ", stringify!($id), " with a module whose ID differs")
        ); )*
        $( impl Registered for $t {} )*

        /// The private fields of a monster (canonical `f`, in Java declaration order): one
        /// variant per class, so a dump or a view names the class.
        #[derive(Clone, Debug, PartialEq)]
        pub enum MonsterAi {
            $( $id(<$t as MonsterClass>::Fields), )*
        }

        $(
            impl $t {
                /// This class's fields of the monster `m`.
                #[allow(dead_code)]
                pub fn f(g: &Game, m: MonRef) -> &<$t as MonsterClass>::Fields {
                    match &g.mons.get(m).ai {
                        MonsterAi::$id(f) => f,
                        other => unreachable!(
                            concat!("not a ", stringify!($id), ": {:?}"),
                            other
                        ),
                    }
                }

                /// This class's fields of the monster `m`, to write.
                #[allow(dead_code)]
                pub fn f_mut(g: &mut Game, m: MonRef) -> &mut <$t as MonsterClass>::Fields {
                    match &mut g.mons.get_mut(m).ai {
                        MonsterAi::$id(f) => f,
                        other => unreachable!(
                            concat!("not a ", stringify!($id), ": {:?}"),
                            other
                        ),
                    }
                }
            }
        )*

        /// Every class of the list, in list order.
        pub const CLASSES: &[ClassInfo<MonsterId>] = &[
            $( ClassInfo {
                id: MonsterId::$id,
                ported: <$t as MonsterClass>::PORTED,
                fields: <<$t as MonsterClass>::Fields as JavaFields>::DECLS,
            }, )*
        ];

        /// Whether the engine implements a monster class: its [`MonsterClass::PORTED`].
        pub fn is_implemented(id: MonsterId) -> bool {
            match id {
                $( MonsterId::$id => <$t as MonsterClass>::PORTED, )*
                // Every id has a class line since Act 4's (A4-M): kept for a future id.
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// The A0 getMove leaves a monster class declares ([`MonsterClass::AI_LEAVES`], M1 plan
        /// Decision 16): the names behind `cov_leaf!`'s indices, and the leaves coverage set
        /// `m1` requires (`coverage::must_hit`). The M0 classes declare none.
        pub fn ai_leaves(id: MonsterId) -> &'static [&'static str] {
            match id {
                $( MonsterId::$id => <$t as MonsterClass>::AI_LEAVES, )*
                #[allow(unreachable_patterns)]
                _ => &[],
            }
        }

        /// The move constants a monster class declares by Java name
        /// ([`MonsterClass::MOVE_CONSTS`]; the M1 classes), checked against
        /// `generated::monsters::MOVES` by a test.
        pub fn move_consts(id: MonsterId) -> &'static [(&'static str, i8)] {
            match id {
                $( MonsterId::$id => <$t as MonsterClass>::MOVE_CONSTS, )*
                #[allow(unreachable_patterns)]
                _ => &[],
            }
        }

        /// The canonical `f` object of a monster's private fields.
        pub fn dump_f(ai: &MonsterAi, cx: &DumpCx<'_>) -> Value {
            match ai {
                $( MonsterAi::$id(f) => f.dump(cx), )*
            }
        }

        /// The private fields of a monster of class `id` from its canonical `f` object
        /// ([`JavaFields::load`]; the state reader, `crate::canonical::load`).
        pub fn load_f(
            id: MonsterId,
            f: &Value,
            cx: &crate::canonical::load::LoadCx<'_>,
        ) -> Result<MonsterAi, crate::canonical::load::LoadError> {
            match id {
                $( MonsterId::$id => Ok(MonsterAi::$id(
                    <<$t as MonsterClass>::Fields as JavaFields>::load(f, cx)?,
                )), )*
                #[allow(unreachable_patterns)]
                _ => Err(crate::canonical::load::LoadError::unsupported(
                    "a monster class outside the list",
                )),
            }
        }

        /// The card objects a monster's private fields hold ([`JavaFields::visit_cards`];
        /// canonical traversal step 7). No monster class in scope declares one.
        pub fn visit_f_cards(ai: &MonsterAi, v: &mut dyn FnMut(crate::cards::CardRef)) {
            match ai {
                $( MonsterAi::$id(f) => f.visit_cards(v), )*
            }
        }

        /// Changes every private field ([`JavaFields::perturb`]; for the env's
        /// non-interference tests).
        pub fn perturb_f(ai: &mut MonsterAi) {
            match ai {
                $( MonsterAi::$id(f) => f.perturb(), )*
            }
        }

        /// Whether a class's move distributions are audited
        /// ([`MonsterClass::MOVE_DIST_AUDITED`]).
        pub fn move_dist_audited(id: MonsterId) -> bool {
            match id {
                $( MonsterId::$id => <$t as MonsterClass>::MOVE_DIST_AUDITED, )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// [`MonsterClass::rolled_damage`] of class `id`.
        pub fn rolled_damage(g: &Game, id: MonsterId) -> Option<RolledDamage> {
            match id {
                $( MonsterId::$id => <$t as MonsterClass>::rolled_damage(g), )*
                #[allow(unreachable_patterns)]
                _ => None,
            }
        }

        /// [`MonsterClass::rolled_field`] of the class of `ai`.
        pub fn rolled_field(ai: &mut MonsterAi) -> Option<&mut i32> {
            match ai {
                $( MonsterAi::$id(f) => <$t as MonsterClass>::rolled_field(f), )*
            }
        }

        /// Whether `ai` is the variant of class `id`.
        pub fn ai_matches(id: MonsterId, ai: &MonsterAi) -> bool {
            match ai {
                $( MonsterAi::$id(_) => id == MonsterId::$id, )*
            }
        }

        /// `monster_dispatch!(id => method(args…))`: calls `method` of the class of `id` (the
        /// base bodies for an id outside the list).
        macro_rules! monster_dispatch {
            ($d idv:expr => $d hook:ident ( $d ( $d a:expr ),* )) => {
                match $d idv {
                    $( MonsterId::$id => <$t as MonsterClass>::$d hook( $d ( $d a ),* ), )*
                    #[allow(unreachable_patterns)]
                    _ => <Base as MonsterClass>::$d hook( $d ( $d a ),* ),
                }
            };
        }
    };
}

monster_classes! {
    beyond {
        MonsterId::AwakenedOne => awakened_one::AwakenedOne,
        MonsterId::Dagger => snake_dagger::SnakeDagger,
        MonsterId::Darkling => darkling::Darkling,
        MonsterId::Deca => deca::Deca,
        MonsterId::Donu => donu::Donu,
        MonsterId::Exploder => exploder::Exploder,
        MonsterId::GiantHead => giant_head::GiantHead,
        MonsterId::Maw => maw::Maw,
        MonsterId::Nemesis => nemesis::Nemesis,
        MonsterId::OrbWalker => orb_walker::OrbWalker,
        MonsterId::Reptomancer => reptomancer::Reptomancer,
        MonsterId::Repulsor => repulsor::Repulsor,
        MonsterId::Serpent => spire_growth::SpireGrowth,
        MonsterId::Spiker => spiker::Spiker,
        MonsterId::TimeEater => time_eater::TimeEater,
        MonsterId::Transient => transient::Transient,
        MonsterId::WrithingMass => writhing_mass::WrithingMass,
    }
    city {
        MonsterId::BanditBear => bandit_bear::BanditBear,
        MonsterId::BanditChild => bandit_pointy::BanditPointy,
        MonsterId::BanditLeader => bandit_leader::BanditLeader,
        MonsterId::BookOfStabbing => book_of_stabbing::BookOfStabbing,
        MonsterId::BronzeAutomaton => bronze_automaton::BronzeAutomaton,
        MonsterId::BronzeOrb => bronze_orb::BronzeOrb,
        MonsterId::Byrd => byrd::Byrd,
        MonsterId::Centurion => centurion::Centurion,
        MonsterId::Champ => champ::Champ,
        MonsterId::Chosen => chosen::Chosen,
        MonsterId::GremlinLeader => gremlin_leader::GremlinLeader,
        MonsterId::Healer => healer::Healer,
        MonsterId::Mugger => mugger::Mugger,
        MonsterId::ShelledParasite => shelled_parasite::ShelledParasite,
        MonsterId::SlaverBoss => taskmaster::Taskmaster,
        MonsterId::SnakePlant => snake_plant::SnakePlant,
        MonsterId::Snecko => snecko::Snecko,
        MonsterId::SphericGuardian => spheric_guardian::SphericGuardian,
        MonsterId::TheCollector => the_collector::TheCollector,
        MonsterId::TorchHead => torch_head::TorchHead,
    }
    ending {
        MonsterId::CorruptHeart => corrupt_heart::CorruptHeart,
        MonsterId::SpireShield => spire_shield::SpireShield,
        MonsterId::SpireSpear => spire_spear::SpireSpear,
    }
    exordium {
        MonsterId::AcidSlimeL => acid_slime_l::AcidSlimeL,
        MonsterId::AcidSlimeM => acid_slime_m::AcidSlimeM,
        MonsterId::AcidSlimeS => acid_slime_s::AcidSlimeS,
        MonsterId::ApologySlime => apology_slime::ApologySlime,
        MonsterId::Cultist => cultist::Cultist,
        MonsterId::FungiBeast => fungi_beast::FungiBeast,
        MonsterId::FuzzyLouseDefensive => louse_defensive::LouseDefensive,
        MonsterId::FuzzyLouseNormal => louse_normal::LouseNormal,
        MonsterId::GremlinFat => gremlin_fat::GremlinFat,
        MonsterId::GremlinNob => gremlin_nob::GremlinNob,
        MonsterId::GremlinThief => gremlin_thief::GremlinThief,
        MonsterId::GremlinTsundere => gremlin_tsundere::GremlinTsundere,
        MonsterId::GremlinWarrior => gremlin_warrior::GremlinWarrior,
        MonsterId::GremlinWizard => gremlin_wizard::GremlinWizard,
        MonsterId::Hexaghost => hexaghost::Hexaghost,
        MonsterId::JawWorm => jaw_worm::JawWorm,
        MonsterId::Lagavulin => lagavulin::Lagavulin,
        MonsterId::Looter => looter::Looter,
        MonsterId::Sentry => sentry::Sentry,
        MonsterId::SlaverBlue => slaver_blue::SlaverBlue,
        MonsterId::SlaverRed => slaver_red::SlaverRed,
        MonsterId::SlimeBoss => slime_boss::SlimeBoss,
        MonsterId::SpikeSlimeL => spike_slime_l::SpikeSlimeL,
        MonsterId::SpikeSlimeM => spike_slime_m::SpikeSlimeM,
        MonsterId::SpikeSlimeS => spike_slime_s::SpikeSlimeS,
        MonsterId::TheGuardian => the_guardian::TheGuardian,
    }
}

// ---------------------------------------------------------------------------------------------
// Dispatchers for the overridable `AbstractMonster` methods.

/// `takeTurn()`. Records the executed move (`nextMove`, which every `takeTurn` switches on) in
/// the public [`MonsterKnow`] and the move coverage (feature `coverage`) first.
pub fn take_turn(g: &mut Game, m: MonRef) {
    let mo = g.mons.get_mut(m);
    let (id, mv) = (mo.id, mo.next_move);
    mo.know.record(mv);
    // Not Java (`MonsterKnow::rolled_seen`): the class's rolled attack, executed while the
    // player has not seen its base damage, reads an amount a determinized world may have drawn
    // again (`crate::world`), and shows it where the hit tells the base.
    if !mo.know.rolled_seen
        && let Some(r) = rolled_damage(g, id).filter(|r| r.mv == mv)
    {
        crate::world::mark_roll_hit(g);
        if abstract_monster::rolled_hit_tells(g, m, r) {
            g.mons.get_mut(m).know.rolled_seen = true;
        }
    }
    cov_move!(g, id, mv);
    // Not Java (`crate::move_dist`): in a group built under Runic Dome the executed move is
    // public from here, and a turn that sets the next move itself fixes its belief. Before that
    // (`crate::world`): the turn reads the move, which a determinized world may have sampled.
    if g.mons.hidden {
        crate::world::mark_move_read(g, m);
        crate::move_dist::before_turn(g, m);
    }
    monster_dispatch!(id => take_turn(g, m))
}

/// [`MonsterClass::script_after`] of the class of `m` (not Java; `crate::move_dist`).
pub fn script_after(g: &mut Game, m: MonRef, a: &EnemyMoveInfo) {
    monster_dispatch!(g.mons.get(m).id => script_after(g, m, a))
}

/// `getMove(num)`.
pub fn get_move(g: &mut Game, m: MonRef, num: i32) {
    monster_dispatch!(g.mons.get(m).id => get_move(g, m, num))
}

/// `usePreBattleAction()`.
pub fn use_pre_battle_action(g: &mut Game, m: MonRef) {
    monster_dispatch!(g.mons.get(m).id => use_pre_battle_action(g, m))
}

/// `die()` → `die(true)`. Cultist and JawWorm add only sound, animation and a talky-only speech
/// bubble before or after `super.die()` (J:monsters/exordium/Cultist.java:103-112,
/// JawWorm.java:122-126), so they keep the base body.
pub fn die(g: &mut Game, m: MonRef) {
    monster_dispatch!(g.mons.get(m).id => die(g, m))
}

/// `changeState(stateName)`.
pub fn change_state(g: &mut Game, m: MonRef, state_name: &'static str) {
    monster_dispatch!(g.mons.get(m).id => change_state(g, m, state_name))
}

/// `damage(info)`: the base is [`abstract_monster::damage`].
pub fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
    monster_dispatch!(g.mons.get(m).id => damage(g, m, info))
}

/// `deathReact()`.
pub fn death_react(g: &mut Game, m: MonRef) {
    monster_dispatch!(g.mons.get(m).id => death_react(g, m))
}

/// The monsters an object of class `id` can spawn ([`MonsterClass::spawns`]).
pub fn spawns(id: MonsterId) -> &'static [MonsterId] {
    monster_dispatch!(id => spawns())
}

/// Whether class `id` spawns without bound ([`MonsterClass::respawns_without_bound`]).
pub fn respawns_without_bound(id: MonsterId) -> bool {
    monster_dispatch!(id => respawns_without_bound())
}

/// How many monster objects one object of class `id` spawns over a combat, its spawns' own
/// spawns included ([`MonsterClass::spawns`]): Slime Boss 6 (two large slimes, each splitting
/// into two medium ones).
pub fn spawn_tree(id: MonsterId) -> usize {
    spawns(id).iter().map(|&c| 1 + spawn_tree(c)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::monsters::MOVES;
    use crate::presets::M1_NEW_MONSTERS;

    /// Each M1 class file's move constants are exactly its `generated::monsters::MOVES` entries
    /// (the jar dump of its `static final byte` fields), by name and byte; every other class's
    /// (the scaffold's, from the Java's own `static final byte` fields) are among them (`MOVES`
    /// also holds the inherited `ESCAPE` of the gremlins).
    #[test]
    fn move_consts_are_the_generated_moves() {
        for c in CLASSES {
            let id = c.id;
            let mut want: Vec<(&str, i8)> = MOVES
                .iter()
                .filter(|d| d.monster == id)
                .map(|d| (d.name, d.byte))
                .collect();
            let mut got = move_consts(id).to_vec();
            want.sort_unstable();
            got.sort_unstable();
            if M1_NEW_MONSTERS.contains(&id) {
                assert_eq!(got, want, "{id:?}");
            } else {
                for m in &got {
                    assert!(
                        want.contains(m),
                        "{id:?}: {m:?} is not a move the jar knows"
                    );
                }
            }
        }
        let n: usize = M1_NEW_MONSTERS
            .iter()
            .map(|&id| move_consts(id).len())
            .sum();
        assert_eq!(n, 19);
    }

    /// The monster classes M2 has ported so far (T5: Looter, the Exordium gremlins, the large
    /// slimes; E1: the Exordium elites; W3B: the Exordium bosses).
    const M2_PORTED: [MonsterId; 14] = [
        MonsterId::Looter,
        MonsterId::GremlinFat,
        MonsterId::GremlinThief,
        MonsterId::GremlinTsundere,
        MonsterId::GremlinWarrior,
        MonsterId::GremlinWizard,
        MonsterId::AcidSlimeL,
        MonsterId::SpikeSlimeL,
        MonsterId::GremlinNob,
        MonsterId::Sentry,
        MonsterId::Lagavulin,
        MonsterId::TheGuardian,
        MonsterId::Hexaghost,
        MonsterId::SlimeBoss,
    ];

    /// The monster classes M5 has ported so far (the first slice: the three TheCity elites;
    /// track MC: the City's hallway monsters; track MB: the Beyond's hallway monsters; track
    /// MCB: the three City bosses and their minions).
    /// MBE: TheBeyond's elites and bosses).
    const M5_PORTED: &[MonsterId] = &[
        MonsterId::BookOfStabbing,
        MonsterId::GremlinLeader,
        MonsterId::SlaverBoss,
        MonsterId::Chosen,
        MonsterId::ShelledParasite,
        MonsterId::SnakePlant,
        MonsterId::Snecko,
        MonsterId::SphericGuardian,
        MonsterId::BanditBear,
        MonsterId::BanditChild,
        MonsterId::BanditLeader,
        MonsterId::Byrd,
        MonsterId::Centurion,
        MonsterId::Healer,
        MonsterId::Mugger,
        MonsterId::Darkling,
        MonsterId::Spiker,
        MonsterId::Repulsor,
        MonsterId::Exploder,
        MonsterId::OrbWalker,
        MonsterId::Serpent,
        MonsterId::Transient,
        MonsterId::Maw,
        MonsterId::WrithingMass,
        MonsterId::Champ,
        MonsterId::BronzeAutomaton,
        MonsterId::BronzeOrb,
        MonsterId::TheCollector,
        MonsterId::TorchHead,
        MonsterId::GiantHead,
        MonsterId::Nemesis,
        MonsterId::Reptomancer,
        MonsterId::Dagger,
        MonsterId::TimeEater,
        MonsterId::AwakenedOne,
        MonsterId::Donu,
        MonsterId::Deca,
    ];

    /// Act 4's classes (A4-M).
    const A4_PORTED: &[MonsterId] = &[
        MonsterId::SpireShield,
        MonsterId::SpireSpear,
        MonsterId::CorruptHeart,
    ];

    /// The M0 classes are implemented; nothing outside M0, M1, [`M2_PORTED`], [`M5_PORTED`] and
    /// [`A4_PORTED`] is (Apology Slime, `getEncounter`'s fallback for an unknown key, never is).
    #[test]
    fn registration_follows_ported() {
        assert!(is_implemented(MonsterId::Cultist) && is_implemented(MonsterId::JawWorm));
        const {
            assert!(
                <exordium::cultist::Cultist as MonsterClass>::PORTED
                    && <exordium::jaw_worm::JawWorm as MonsterClass>::PORTED
            )
        };
        for id in MonsterId::ALL {
            if is_implemented(id) {
                assert!(
                    [MonsterId::Cultist, MonsterId::JawWorm].contains(&id)
                        || M1_NEW_MONSTERS.contains(&id)
                        || M2_PORTED.contains(&id)
                        || M5_PORTED.contains(&id)
                        || A4_PORTED.contains(&id),
                    "{id:?}"
                );
            }
        }
        assert!(A4_PORTED.iter().all(|&id| is_implemented(id)));
        assert!(!is_implemented(MonsterId::ApologySlime));
    }

    /// The group API: a new group empties the list and advances the epoch, spawn ordinals
    /// continue, and a discarded candidate leaves the list with its ordinal burnt.
    #[test]
    fn group_api() {
        let mut g = MonsterGroup::default();
        g.begin_group(6);
        assert_eq!(g.combat_epoch, 1);
        assert!(g.list.capacity() >= 6);
        let a = g.alloc_ref();
        g.push_new(a, MonsterId::Cultist, 54, 0.0, cultist_ai());
        let b = g.alloc_ref();
        g.push_new(b, MonsterId::Cultist, 54, 0.0, cultist_ai())
            .c
            .hp = 7;
        let c = g.alloc_ref();
        g.push_new(c, MonsterId::Cultist, 54, 0.0, cultist_ai());
        assert_eq!(g.get(b).c.hp, 7);
        g.discard_candidate(b);
        assert_eq!(g.list.iter().map(|m| m.r).collect::<Vec<_>>(), [a, c]);
        assert_eq!(g.alloc_ref(), MonRef(3));
        g.begin_group(6);
        assert!(g.list.is_empty());
        assert_eq!((g.combat_epoch, g.next_ref), (2, 4));
    }

    /// A spawned monster: `detach` moves the just-built monster out of the list (it must be the
    /// last one), `get` still finds it, `position` does not; `add_monster` inserts it (a negative
    /// index at 0); a new group drops any pending monster.
    #[test]
    fn pending_monsters() {
        let mut g = MonsterGroup::default();
        g.begin_group(6);
        let a = g.alloc_ref();
        g.push_new(a, MonsterId::Cultist, 54, 0.0, cultist_ai());
        let b = g.alloc_ref();
        g.push_new(b, MonsterId::Cultist, 54, 0.0, cultist_ai());
        g.detach(b);
        assert_eq!(g.list.len(), 1);
        assert!(g.is_pending(b) && !g.is_pending(a));
        assert_eq!(g.position(b), None);
        g.get_mut(b).c.hp = 9;
        assert_eq!(g.get(b).c.hp, 9);
        g.add_monster(-3, b);
        assert_eq!(g.list.iter().map(|m| m.r).collect::<Vec<_>>(), [b, a]);
        assert!(g.pending.is_empty());
        let c = g.alloc_ref();
        g.push_new(c, MonsterId::Cultist, 54, 0.0, cultist_ai());
        g.detach(c);
        g.begin_group(6);
        assert!(g.pending.is_empty() && g.list.is_empty());
    }

    /// `detach` is only for the monster just built.
    #[test]
    #[should_panic(expected = "not the monster just constructed")]
    fn detach_only_the_last_built() {
        let mut g = MonsterGroup::default();
        g.begin_group(6);
        let a = g.alloc_ref();
        g.push_new(a, MonsterId::Cultist, 54, 0.0, cultist_ai());
        let b = g.alloc_ref();
        g.push_new(b, MonsterId::Cultist, 54, 0.0, cultist_ai());
        g.detach(a);
    }

    fn cultist_ai() -> MonsterAi {
        MonsterAi::Cultist(exordium::cultist::Fields {
            first_move: true,
            said_power: false,
            ritual_amount: 3,
            talky: false,
        })
    }
}
