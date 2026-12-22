//! Java: (none) — `canonical_fields.json` (docs/contracts/canonical_state.md §13): the per-class
//! private fields both engines dump, exported from the engine's own declarations so the oracle
//! dumps exactly the same field set (`configure`, protocol.md §4.2).
//!
//! A content class declares its private fields once, with [`java_fields!`](crate::java_fields):
//! the struct that holds them, their declaration ([`JavaFields::DECLS`]) and their dump
//! ([`JavaFields::dump`]) come from that one list, and the family's class list
//! (`powers::CLASSES`, `monsters::CLASSES`, …) carries every class into the export.

use crate::canonical::dump::DumpCx;
use crate::canonical::json::{Value, fnv1a64};
use crate::canonical::load::{self, LoadCx, LoadError};
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::monsters::MonRef;

/// A canonical field type (§13 table) and its Java counterparts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldType {
    Bool,
    Int,
    Long,
    Float,
    Double,
    String,
    Enum,
    Creature,
    Card,
    Cards,
    IntList,
    DamageInfo,
    MoveInfo,
    Power,
    Action,
    /// Format 2 (M3): a `List<String>` of ids, a relic (its id), a list of relics, a potion.
    StringList,
    Relic,
    Relics,
    Potion,
    /// `ArrayList<NeowReward>` (`NeowEvent.rewards`): a list of `{activated, cursed, drawback,
    /// drawback_def, hp_bonus, type}` records (canonical_state.md §13).
    NeowRewards,
    /// A `java.util.UUID` (M3 track X: RitualDaggerAction's): the card table's uuid class
    /// (canonical_state.md §5.2), -1 when no card of the table holds it.
    Uuid,
    /// M5: an `AbstractMonster[]` (`GremlinLeader.gremlins`): a list of creature references
    /// (the `creature` encoding per element, null for an empty slot).
    Creatures,
    /// M5: a `Map<Integer, AbstractCreature>` (`TheCollector.enemySlots`, a `HashMap<Integer,
    /// AbstractMonster>`): its entries as `[key, creature]` pairs in ascending key order.
    CreatureMap,
    /// The multi-character port (S5): an `AbstractOrb` (`ChannelAction.orbType`): an orb record
    /// (canonical_state.md §9.4) or null.
    Orb,
    /// A `List<AbstractOrb>` (the player's `orbs`): a list of orb records.
    Orbs,
    /// An `AbstractStance` (`ChangeStanceAction.newStance`): a stance record (§9.5) or null.
    Stance,
}

impl FieldType {
    pub const fn name(self) -> &'static str {
        match self {
            FieldType::Bool => "bool",
            FieldType::Int => "int",
            FieldType::Long => "long",
            FieldType::Float => "float",
            FieldType::Double => "double",
            FieldType::String => "string",
            FieldType::Enum => "enum",
            FieldType::Creature => "creature",
            FieldType::Card => "card",
            FieldType::Cards => "cards",
            FieldType::IntList => "int_list",
            FieldType::DamageInfo => "damage_info",
            FieldType::MoveInfo => "move_info",
            FieldType::Power => "power",
            FieldType::Action => "action",
            FieldType::StringList => "string_list",
            FieldType::Relic => "relic",
            FieldType::Relics => "relics",
            FieldType::Potion => "potion",
            FieldType::NeowRewards => "neow_rewards",
            FieldType::Uuid => "uuid",
            FieldType::Creatures => "creatures",
            FieldType::CreatureMap => "creature_map",
            FieldType::Orb => "orb",
            FieldType::Orbs => "orbs",
            FieldType::Stance => "stance",
        }
    }
}

/// One private field: its Java name, canonical type, whether it is a literal `TICK` countdown,
/// and whether FAST_MODE decides its value (both masked by the canon-completeness gate, §12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldDecl {
    pub name: &'static str,
    pub ty: FieldType,
    pub countdown: bool,
    pub fast_dependent: bool,
}

impl FieldDecl {
    pub const fn new(name: &'static str, ty: FieldType) -> Self {
        FieldDecl {
            name,
            ty,
            countdown: false,
            fast_dependent: false,
        }
    }

    pub const fn countdown(name: &'static str, ty: FieldType) -> Self {
        FieldDecl {
            name,
            ty,
            countdown: true,
            fast_dependent: false,
        }
    }

    /// A field whose value FAST_MODE decides (e.g. `Cultist.talky`, set from FAST_MODE in the
    /// constructor): the engine runs FAST_MODE only, so the jar at FAST_MODE off differs here
    /// by construction, and the canon gate masks it (§12).
    pub const fn fast_dependent(name: &'static str, ty: FieldType) -> Self {
        FieldDecl {
            name,
            ty,
            countdown: false,
            fast_dependent: true,
        }
    }

    fn to_value(self) -> Value {
        let mut pairs = vec![
            ("name", Value::str(self.name)),
            ("type", Value::str(self.ty.name())),
        ];
        if self.countdown {
            pairs.push(("countdown", Value::Bool(true)));
        }
        if self.fast_dependent {
            pairs.push(("fast_dependent", Value::Bool(true)));
        }
        Value::obj(pairs)
    }
}

/// `kind` of a class entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassKind {
    Action,
    Monster,
    Power,
    Relic,
    Effect,
    Card,
    Potion,
    /// An `AbstractEvent` subclass (M3; canonical_state.md §13 "later `event`").
    Event,
    /// An `AbstractOrb` subclass (the multi-character port; its fixed record is §9.4's).
    Orb,
    /// An `AbstractStance` subclass (the multi-character port; its fixed record is §9.5's).
    Stance,
}

impl ClassKind {
    pub const fn name(self) -> &'static str {
        match self {
            ClassKind::Action => "action",
            ClassKind::Monster => "monster",
            ClassKind::Power => "power",
            ClassKind::Relic => "relic",
            ClassKind::Effect => "effect",
            ClassKind::Card => "card",
            ClassKind::Potion => "potion",
            ClassKind::Event => "event",
            ClassKind::Orb => "orb",
            ClassKind::Stance => "stance",
        }
    }
}

/// A logic effect's class (DESIGN §4.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    Ctor,
    Immediate,
    Deferred,
    Process,
}

impl Timing {
    pub const fn name(self) -> &'static str {
        match self {
            Timing::Ctor => "CTOR",
            Timing::Immediate => "IMMEDIATE",
            Timing::Deferred => "DEFERRED",
            Timing::Process => "PROCESS",
        }
    }
}

/// One `classes` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassDecl {
    pub name: &'static str,
    pub kind: ClassKind,
    pub cosmetic: bool,
    pub fast_dependent: bool,
    pub timing: Option<Timing>,
    pub fields: &'static [FieldDecl],
}

/// A Rust type that holds one declared Java field: its canonical type (§13 table) and its
/// canonical value.
pub trait CanonField {
    const TY: FieldType;
    fn canon(&self, cx: &DumpCx<'_>) -> Value;
    /// Changes the value to a different one ([`JavaFields::perturb`]).
    fn perturb(&mut self);
    /// The card objects the value holds, in dump order: a `card` or a `cards` value's
    /// (canonical traversal step 7, a power's or a monster's `f`, and step 4's power-valued
    /// action fields, canonical_state.md §5.1). Nothing for the other types. The relics'
    /// master-deck cards and the events' cards are steps 1, 8 and 9b, which do not use it.
    fn visit_cards(&self, _v: &mut dyn FnMut(CardRef)) {}
    /// The value whose canonical form is `v`: the inverse of [`CanonField::canon`], for the
    /// state reader ([`crate::canonical::load`]). A reference (a card ordinal, a creature) is
    /// resolved against the objects `cx` has loaded.
    fn load(v: &Value, cx: &LoadCx<'_>) -> Result<Self, LoadError>
    where
        Self: Sized;
}

impl CanonField for bool {
    const TY: FieldType = FieldType::Bool;
    fn canon(&self, _cx: &DumpCx<'_>) -> Value {
        Value::Bool(*self)
    }
    fn load(v: &Value, _cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        load::as_bool(v)
    }
    fn perturb(&mut self) {
        *self = !*self;
    }
}

impl CanonField for i32 {
    const TY: FieldType = FieldType::Int;
    fn canon(&self, _cx: &DumpCx<'_>) -> Value {
        Value::Int(i64::from(*self))
    }
    fn load(v: &Value, _cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        load::as_i32(v)
    }
    fn perturb(&mut self) {
        *self = self.wrapping_add(3);
    }
}

impl CanonField for f32 {
    const TY: FieldType = FieldType::Float;
    fn canon(&self, _cx: &DumpCx<'_>) -> Value {
        Value::f32(*self)
    }
    fn load(v: &Value, _cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        load::as_f32(v)
    }
    fn perturb(&mut self) {
        *self += 1.0;
    }
}

impl CanonField for Option<Creature> {
    const TY: FieldType = FieldType::Creature;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        cx.creature(*self)
    }
    fn load(v: &Value, cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        cx.creature(v)
    }
    fn perturb(&mut self) {
        *self = match *self {
            None => Some(Creature::Player),
            Some(Creature::Player) => None,
            Some(Creature::Monster(m)) => Some(Creature::Monster(MonRef(m.0.wrapping_add(1)))),
        };
    }
}

/// An `AbstractMonster[]` of fixed length (M5: `GremlinLeader.gremlins`, 3 slots): each slot a
/// creature reference or null (canonical_state.md §13 `creatures`).
impl<const N: usize> CanonField for [Option<MonRef>; N] {
    const TY: FieldType = FieldType::Creatures;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        Value::Arr(
            self.iter()
                .map(|m| cx.creature(m.map(Creature::Monster)))
                .collect(),
        )
    }
    fn load(v: &Value, cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        let a = load::as_arr(v)?;
        if a.len() != N {
            return Err(LoadError::bad(format!(
                "{} creature slots where the field holds {N}",
                a.len()
            )));
        }
        let mut out = [None; N];
        for (slot, e) in out.iter_mut().zip(a) {
            *slot = cx.monster(e)?;
        }
        Ok(out)
    }
    /// The first slot changes (empty becomes the episode's first monster, a held one empty).
    fn perturb(&mut self) {
        if let Some(s) = self.first_mut() {
            *s = match *s {
                None => Some(MonRef(0)),
                Some(_) => None,
            };
        }
    }
}

/// The keys a [`CreatureMap`] can hold: `0..CREATURE_MAP_KEYS`.
pub const CREATURE_MAP_KEYS: usize = 3;

/// A `HashMap<Integer, AbstractMonster>` (M5: `TheCollector.enemySlots`, whose keys are 1 and 2),
/// by key: entry `k` is key `k`'s monster, `None` while the map has no key `k` (the Collector
/// never puts a null value). A fixed array, so a put allocates nothing; a key outside
/// `0..CREATURE_MAP_KEYS` panics. Java's iteration order over such keys is ascending: an
/// `Integer`'s hash is its value, and `HashMap` puts a hash below its table size (16 at least) in
/// the bucket of that index, so [`CreatureMap::iter`] is `entrySet()`'s order. Canonical type
/// `creature_map`: `[[key, creature]]` in ascending key order (canonical_state.md §13).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreatureMap(pub [Option<MonRef>; CREATURE_MAP_KEYS]);

impl CreatureMap {
    /// `get(key)`.
    pub fn get(&self, key: i32) -> Option<MonRef> {
        self.0[Self::index(key)]
    }

    /// `put(key, m)`: a new entry, or the key's value replaced.
    pub fn put(&mut self, key: i32, m: MonRef) {
        self.0[Self::index(key)] = Some(m);
    }

    /// `entrySet()` in its iteration order: `(key, value)` by ascending key.
    pub fn iter(&self) -> impl Iterator<Item = (i32, MonRef)> + '_ {
        self.0
            .iter()
            .enumerate()
            .filter_map(|(k, m)| m.map(|m| (k as i32, m)))
    }

    fn index(key: i32) -> usize {
        usize::try_from(key)
            .ok()
            .filter(|&k| k < CREATURE_MAP_KEYS)
            .unwrap_or_else(|| panic!("CreatureMap: key {key} outside 0..{CREATURE_MAP_KEYS}"))
    }
}

impl CanonField for CreatureMap {
    const TY: FieldType = FieldType::CreatureMap;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        Value::Arr(
            self.iter()
                .map(|(k, m)| {
                    Value::Arr(vec![
                        Value::Int(i64::from(k)),
                        cx.creature(Some(Creature::Monster(m))),
                    ])
                })
                .collect(),
        )
    }
    fn load(v: &Value, cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        let mut out = CreatureMap::default();
        for e in load::as_arr(v)? {
            let pair = load::as_arr(e)?;
            let [k, m] = pair else {
                return Err(LoadError::bad(
                    "a creature map entry that is no [key, creature]",
                ));
            };
            let k = load::as_i32(k)?;
            if usize::try_from(k).map_or(true, |k| k >= CREATURE_MAP_KEYS) {
                return Err(LoadError::bad(format!("creature map key {k}")));
            }
            let m = cx
                .monster(m)?
                .ok_or_else(|| LoadError::bad("a creature map entry without a monster"))?;
            out.put(k, m);
        }
        Ok(out)
    }
    /// Key 1's entry changes (an empty one becomes the episode's first monster, a held one
    /// none).
    fn perturb(&mut self) {
        self.0[1] = match self.0[1] {
            None => Some(MonRef(0)),
            Some(_) => None,
        };
    }
}

impl CanonField for Option<CardRef> {
    const TY: FieldType = FieldType::Card;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        cx.card_opt(*self)
    }
    fn load(v: &Value, cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        cx.card_opt(v)
    }
    fn visit_cards(&self, v: &mut dyn FnMut(CardRef)) {
        if let Some(c) = *self {
            v(c);
        }
    }
    /// A held card becomes none (a fresh handle could name a card that does not exist).
    fn perturb(&mut self) {
        *self = match *self {
            None => None,
            Some(_) => None,
        };
    }
}

/// An `AbstractRelic` field of an event, held by id: the relic the event handed out (Golden
/// Idol's `relicMetric`, We Meet Again's `givenRelic`) or put in the rewards (Dead Adventurer's
/// `relicRewardMetric`). The record is the live object's (canonical_state.md §13 `relic`):
/// [`DumpCx::relic_by_id`] finds it in `player.relics`, then in the reward lists.
impl CanonField for Option<crate::generated::ids::RelicId> {
    const TY: FieldType = FieldType::Relic;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        match *self {
            Some(id) => cx.relic_by_id(id),
            None => Value::Null,
        }
    }
    /// The record's id: the object itself is the held relic's or a reward item's.
    fn load(v: &Value, _cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        if v.is_null() {
            return Ok(None);
        }
        load::relic_id(load::key(v, "id")?).map(Some)
    }
    fn perturb(&mut self) {
        *self = match *self {
            None => Some(crate::generated::ids::RelicId::Circlet),
            Some(_) => None,
        };
    }
}

/// An `AbstractRelic` field of an event whose object can leave the player's relics while the
/// event keeps it (N'loth's `choice1`, `choice2` and `gift`, J:events/shrines/Nloth.java:26-28):
/// canonical type `relic`, the live object's record (canonical_state.md §13).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum EventRelic {
    #[default]
    None,
    /// A relic the player holds: the `copy`-th of the held relics with this id, in
    /// `player.relics` order (Java's reference to that object; a player can hold two copies).
    Held {
        id: crate::generated::ids::RelicId,
        copy: u8,
    },
    /// An object no relic list holds: a relic the player lost (`loseRelic` removed it; Java's
    /// field keeps it, with its counter and flags as they were) or a new relic not obtained
    /// (N'loth's `gift` before the trade, a duplicate Circlet the obtain dropped).
    Object(Box<crate::relics::Relic>),
}

impl EventRelic {
    /// The relic's id.
    pub fn id(&self) -> Option<crate::generated::ids::RelicId> {
        match self {
            EventRelic::None => None,
            EventRelic::Held { id, .. } => Some(*id),
            EventRelic::Object(r) => Some(r.id),
        }
    }
}

impl CanonField for EventRelic {
    const TY: FieldType = FieldType::Relic;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        match self {
            EventRelic::None => Value::Null,
            EventRelic::Held { id, copy } => {
                match cx
                    .g
                    .player
                    .relics
                    .iter()
                    .filter(|r| r.id == *id)
                    .nth(*copy as usize)
                {
                    Some(r) => cx.relic(r),
                    // Not held any more without the event's knowing: the first record by id.
                    None => cx.relic_by_id(*id),
                }
            }
            EventRelic::Object(r) => cx.relic(r),
        }
    }
    /// A held relic when the player holds one of the record's id with the record's counter and
    /// flags (the first such copy), else an object of its own with the record's values. (Among
    /// the flags `isDone`: a gift not handed over yet, N'loth's, is not the player's own copy.)
    fn load(v: &Value, cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        if v.is_null() {
            return Ok(EventRelic::None);
        }
        let r = cx.relic(v)?;
        let held = cx.relics.iter().filter(|h| h.id == r.id).position(|h| {
            h.counter == r.counter
                && h.grayscale == r.grayscale
                && h.used_up == r.used_up
                && h.is_done == r.is_done
                && h.data == r.data
        });
        Ok(match held {
            Some(copy) => EventRelic::Held {
                id: r.id,
                copy: copy as u8,
            },
            None => EventRelic::Object(Box::new(r)),
        })
    }
    fn perturb(&mut self) {
        *self = match self {
            EventRelic::None => EventRelic::Held {
                id: crate::generated::ids::RelicId::Circlet,
                copy: 0,
            },
            _ => EventRelic::None,
        };
    }
}

/// An `AbstractPotion` field of an event, held by id (We Meet Again's `potionOption`, the
/// player's potion it offers; Java keeps the reference after `removePotion`): `{"id"}` or null
/// (canonical_state.md §13 `potion`).
impl CanonField for Option<crate::generated::ids::PotionId> {
    const TY: FieldType = FieldType::Potion;
    fn canon(&self, _cx: &DumpCx<'_>) -> Value {
        Value::opt(*self, |p| Value::obj([("id", Value::str(p.java_id()))]))
    }
    fn load(v: &Value, _cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        if v.is_null() {
            return Ok(None);
        }
        load::potion_id(load::key(v, "id")?).map(Some)
    }
    fn perturb(&mut self) {
        *self = match *self {
            None => Some(crate::generated::ids::PotionId::BloodPotion),
            Some(_) => None,
        };
    }
}

/// An `AbstractOrb` field (`ChannelAction.orbType`, `RedoAction.orb`): the orb's logic state by
/// value, `None` for null. Java's field is a reference: a holder that must follow the object
/// (an orb still in the player's slots, whose amounts Focus moves) keeps the copy current
/// itself.
impl CanonField for Option<crate::orbs::Orb> {
    const TY: FieldType = FieldType::Orb;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        Value::opt(self.as_ref(), |o| cx.orb(o))
    }
    fn load(v: &Value, _cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        if v.is_null() {
            return Ok(None);
        }
        load::orb(v).map(Some)
    }
    fn perturb(&mut self) {
        *self = match *self {
            None => Some(crate::orbs::Orb::EMPTY),
            Some(_) => None,
        };
    }
}

/// A `List<AbstractOrb>` (the player's `orbs`): the orb records in list order.
impl CanonField for crate::orbs::OrbSlots {
    const TY: FieldType = FieldType::Orbs;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        cx.orbs(self.as_slice())
    }
    fn load(v: &Value, _cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        load::orbs(v)
    }
    /// One more empty slot, or one fewer at the cap.
    fn perturb(&mut self) {
        if self.len() < crate::orbs::MAX_ORBS {
            self.push(crate::orbs::Orb::EMPTY);
        } else {
            self.pop();
        }
    }
}

/// An `AbstractStance` field that is never null: the stance's class.
impl CanonField for crate::generated::ids::StanceId {
    const TY: FieldType = FieldType::Stance;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        cx.stance(*self)
    }
    fn load(v: &Value, _cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        load::stance(v)
    }
    /// The next stance id.
    fn perturb(&mut self) {
        use crate::generated::ids::StanceId;
        *self = StanceId::ALL[(self.index() + 1) % StanceId::COUNT];
    }
}

/// An `AbstractStance` field that starts null (`ChangeStanceAction.newStance`,
/// J:actions/watcher/ChangeStanceAction.java:13).
impl CanonField for Option<crate::generated::ids::StanceId> {
    const TY: FieldType = FieldType::Stance;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        Value::opt(*self, |s| cx.stance(s))
    }
    fn load(v: &Value, _cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        if v.is_null() {
            return Ok(None);
        }
        load::stance(v).map(Some)
    }
    fn perturb(&mut self) {
        *self = match *self {
            None => Some(crate::generated::ids::StanceId::Neutral),
            Some(_) => None,
        };
    }
}

impl CanonField for Vec<&'static str> {
    const TY: FieldType = FieldType::StringList;
    fn canon(&self, _cx: &DumpCx<'_>) -> Value {
        Value::Arr(self.iter().map(|s| Value::str(s)).collect())
    }
    /// The strings are ids (cards, relics, potions) in every class that declares such a list:
    /// each becomes the id's own static name ([`load::intern`]).
    fn load(v: &Value, _cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        if v.is_null() {
            return Ok(Vec::new());
        }
        load::as_arr(v)?
            .iter()
            .map(|s| load::as_str(s).map(load::intern))
            .collect()
    }
    fn perturb(&mut self) {
        self.push("perturbed");
    }
}

impl CanonField for Vec<CardRef> {
    const TY: FieldType = FieldType::Cards;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        cx.cards(self)
    }
    fn load(v: &Value, cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        if v.is_null() {
            return Ok(Vec::new());
        }
        cx.cards(v)
    }
    fn visit_cards(&self, v: &mut dyn FnMut(CardRef)) {
        for &c in self {
            v(c);
        }
    }
    /// The held cards become none (a fresh handle could name a card that does not exist).
    fn perturb(&mut self) {
        self.clear();
    }
}

/// A master-deck card held by reference (`AbstractCard` fields of the events that point into
/// `player.masterDeck`: We Meet Again's `cardOption`, Note For Yourself's `saveCard`), as the
/// card's `uid` ([`crate::cards::Card::uid`]); canonical type `card` (the master card's ordinal).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MasterCard(pub Option<u32>);

impl CanonField for MasterCard {
    const TY: FieldType = FieldType::Card;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        cx.master_card_opt(self.0)
    }
    fn load(v: &Value, cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        cx.master_uid_opt(v).map(MasterCard)
    }
    fn perturb(&mut self) {
        self.0 = None;
    }
}

/// A master-deck card held by reference that its holder keeps after it leaves the deck (We Meet
/// Again's `cardOption`, given away by the event, J:events/shrines/WeMeetAgain.java:103-104; the
/// Bottled relics' `card`, transformed or given away, J:relics/BottledFlame.java:13-14: Java's
/// object stays live in the field): the card's `uid` while it is in the master deck (dumped as
/// its master ordinal, like [`MasterCard`]), then the removed card moved into the arena once,
/// one handle shared by every field that names the object (visited at traversal step 9b for an
/// event, the event's `held_cards`, and at step 8 for a relic, so it gets an ordinal and a
/// record of its own, as the jar's live object does). A relic keeps it across combats:
/// `preBattlePrep` moves it into each new arena (`relics::clear_arena_keeping_held_cards`).
/// Canonical type `card`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DeckCard {
    #[default]
    None,
    Master(u32),
    Held(CardRef),
}

impl DeckCard {
    /// The master card's `uid`, while the card is in the master deck.
    pub fn master(self) -> Option<u32> {
        match self {
            DeckCard::Master(u) => Some(u),
            _ => None,
        }
    }

    /// The arena copy, once the card has left the master deck.
    pub fn held(self) -> Option<CardRef> {
        match self {
            DeckCard::Held(c) => Some(c),
            _ => None,
        }
    }
}

impl CanonField for DeckCard {
    const TY: FieldType = FieldType::Card;
    fn canon(&self, cx: &DumpCx<'_>) -> Value {
        match *self {
            DeckCard::None => Value::Null,
            DeckCard::Master(u) => cx.master_card_opt(Some(u)),
            DeckCard::Held(c) => cx.card(c),
        }
    }
    fn load(v: &Value, cx: &LoadCx<'_>) -> Result<Self, LoadError> {
        cx.deck_card(v)
    }
    fn perturb(&mut self) {
        *self = DeckCard::None;
    }
}

/// `java_enum! { pub enum CurScreen { Intro = "INTRO", Result = "RESULT" } }`: a Java enum field
/// type (canonical type `enum`, dumped as the constant's name; `perturb` moves to the next
/// constant). The first constant is the `Default`.
#[macro_export]
macro_rules! java_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident { $( $v:ident = $java:literal ),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $( $v, )+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[ $( $name::$v, )+ ];

            /// The Java constant's name.
            pub const fn java_name(self) -> &'static str {
                match self {
                    $( $name::$v => $java, )+
                }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::ALL[0]
            }
        }

        impl $crate::canonical::fields::CanonField for $name {
            const TY: $crate::canonical::fields::FieldType =
                $crate::canonical::fields::FieldType::Enum;
            fn canon(
                &self,
                _cx: &$crate::canonical::dump::DumpCx<'_>,
            ) -> $crate::canonical::json::Value {
                $crate::canonical::json::Value::str(self.java_name())
            }
            fn perturb(&mut self) {
                let i = Self::ALL.iter().position(|v| v == self).unwrap_or(0);
                *self = Self::ALL[(i + 1) % Self::ALL.len()];
            }
            fn load(
                v: &$crate::canonical::json::Value,
                _cx: &$crate::canonical::load::LoadCx<'_>,
            ) -> Result<Self, $crate::canonical::load::LoadError> {
                let s = $crate::canonical::load::as_str(v)?;
                Self::ALL
                    .iter()
                    .copied()
                    .find(|e| e.java_name() == s)
                    .ok_or_else(|| {
                        $crate::canonical::load::LoadError::bad(format!(
                            concat!("no ", stringify!($name), " constant {:?}"),
                            s
                        ))
                    })
            }
        }

        /// A Java enum field that starts null.
        impl $crate::canonical::fields::CanonField for Option<$name> {
            const TY: $crate::canonical::fields::FieldType =
                $crate::canonical::fields::FieldType::Enum;
            fn canon(
                &self,
                _cx: &$crate::canonical::dump::DumpCx<'_>,
            ) -> $crate::canonical::json::Value {
                match self {
                    Some(v) => $crate::canonical::json::Value::str(v.java_name()),
                    None => $crate::canonical::json::Value::Null,
                }
            }
            fn perturb(&mut self) {
                *self = match self {
                    None => Some(<$name>::ALL[0]),
                    Some(_) => None,
                };
            }
            fn load(
                v: &$crate::canonical::json::Value,
                cx: &$crate::canonical::load::LoadCx<'_>,
            ) -> Result<Self, $crate::canonical::load::LoadError> {
                if v.is_null() {
                    return Ok(None);
                }
                <$name as $crate::canonical::fields::CanonField>::load(v, cx).map(Some)
            }
        }
    };
}

/// The private fields of one content class (a [`java_fields!`](crate::java_fields) struct):
/// their declarations in Java declaration order, and the canonical `f` object.
pub trait JavaFields {
    const DECLS: &'static [FieldDecl];
    fn dump(&self, cx: &DumpCx<'_>) -> Value;
    /// Changes every field's value. Game logic never calls it: the env's non-interference tests
    /// do, to check that the observation reads no private field it does not whitelist, for
    /// every class without naming it.
    fn perturb(&mut self);
    /// The card objects the declared fields hold, in declaration order
    /// ([`CanonField::visit_cards`]): what the canonical traversal meets in a power's or a
    /// monster's `f` (step 7) before it dumps it.
    fn visit_cards(&self, _v: &mut dyn FnMut(CardRef)) {}
    /// The fields an `f` object holds: the inverse of [`JavaFields::dump`], for the state
    /// reader ([`crate::canonical::load`]). A field outside the declaration (`[undeclared]`,
    /// `[rust_only]`) is not in `f` and starts at its type's default.
    fn load(f: &Value, cx: &LoadCx<'_>) -> Result<Self, LoadError>
    where
        Self: Sized;
}

/// `java_fields! { pub struct Fields { rust_name: Type = "javaName", … } }`: the private
/// instance fields of a content class, in Java declaration order (check with javap), declared
/// once. It expands to the struct, to [`JavaFields::DECLS`] (the class's `canonical_fields.json`
/// entry), to [`JavaFields::dump`] (its `f` object) and to [`JavaFields::perturb`], so they
/// cannot disagree. A field's
/// type must implement [`CanonField`]. A trailing `[countdown]` or `[fast_dependent]` sets that
/// flag ([`FieldDecl::countdown`], [`FieldDecl::fast_dependent`]). The struct derives `Clone`,
/// `Debug` and `PartialEq` (not `Eq`: a field may be an `f32`).
///
/// Two flags keep a field in the struct but out of the declaration, the dump and the perturb:
/// `[undeclared]` for a Java field with no canonical type (an `AnimatedNpc`, a texture, the
/// Wheel's animation angles and timers; it must then be in the oracle gate's `UNDECLARED_ALLOWED`
/// with the reason, xtask/src/oracle_gate.rs) and `[rust_only]` for a field that is a representation of
/// the port, not a Java field (a pending click, a card's `isFlipped` kept beside the event's
/// cards). Such a field's type need not implement [`CanonField`]; it needs `Clone`, `Debug` and
/// `PartialEq`.
#[macro_export]
macro_rules! java_fields {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $( $(#[$fmeta:meta])* $f:ident : $t:ty = $java:literal $([$flag:ident])? ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name {
            $( $(#[$fmeta])* pub $f: $t, )*
        }

        impl $crate::canonical::fields::JavaFields for $name {
            const DECLS: &'static [$crate::canonical::fields::FieldDecl] = {
                const OPTS: &[Option<$crate::canonical::fields::FieldDecl>] = &[
                    $( $crate::java_fields!(@decl $java, $t $(, $flag)?), )*
                ];
                const N: usize = $crate::canonical::fields::count_declared(OPTS);
                const ARR: [$crate::canonical::fields::FieldDecl; N] =
                    $crate::canonical::fields::compact_declared(OPTS);
                &ARR
            };

            fn dump(
                &self,
                #[allow(unused_variables)] cx: &$crate::canonical::dump::DumpCx<'_>,
            ) -> $crate::canonical::json::Value {
                let pairs: [Option<(&str, $crate::canonical::json::Value)>; { 0 $( + { let _ = stringify!($f); 1 } )* }] = [
                    $( $crate::java_fields!(@dump cx, self.$f, $java $(, $flag)?), )*
                ];
                $crate::canonical::json::Value::obj(pairs.into_iter().flatten())
            }

            fn perturb(&mut self) {
                $( $crate::java_fields!(@perturb self.$f $(, $flag)?); )*
            }

            fn visit_cards(
                &self,
                #[allow(unused_variables)] v: &mut dyn FnMut($crate::cards::CardRef),
            ) {
                $( $crate::java_fields!(@visit self.$f, v $(, $flag)?); )*
            }

            fn load(
                #[allow(unused_variables)] f: &$crate::canonical::json::Value,
                #[allow(unused_variables)] cx: &$crate::canonical::load::LoadCx<'_>,
            ) -> Result<Self, $crate::canonical::load::LoadError> {
                Ok($name {
                    $( $f: $crate::java_fields!(@load f, cx, $t, $java $(, $flag)?), )*
                })
            }
        }
    };
    (@load $fv:ident, $cx:ident, $t:ty, $java:literal) => {
        $crate::canonical::load::field::<$t>($fv, $java, $cx)?
    };
    (@load $fv:ident, $cx:ident, $t:ty, $java:literal, countdown) => {
        $crate::canonical::load::field::<$t>($fv, $java, $cx)?
    };
    (@load $fv:ident, $cx:ident, $t:ty, $java:literal, fast_dependent) => {
        $crate::canonical::load::field::<$t>($fv, $java, $cx)?
    };
    (@load $fv:ident, $cx:ident, $t:ty, $java:literal, undeclared) => {
        <$t as Default>::default()
    };
    (@load $fv:ident, $cx:ident, $t:ty, $java:literal, rust_only) => {
        <$t as Default>::default()
    };
    (@decl $java:literal, $t:ty) => {
        Some($crate::canonical::fields::FieldDecl::new(
            $java,
            <$t as $crate::canonical::fields::CanonField>::TY,
        ))
    };
    (@decl $java:literal, $t:ty, countdown) => {
        Some($crate::canonical::fields::FieldDecl::countdown(
            $java,
            <$t as $crate::canonical::fields::CanonField>::TY,
        ))
    };
    (@decl $java:literal, $t:ty, fast_dependent) => {
        Some($crate::canonical::fields::FieldDecl::fast_dependent(
            $java,
            <$t as $crate::canonical::fields::CanonField>::TY,
        ))
    };
    (@decl $java:literal, $t:ty, undeclared) => {
        None
    };
    (@decl $java:literal, $t:ty, rust_only) => {
        None
    };
    (@dump $cx:ident, $e:expr, $java:literal) => {
        Some(($java, $crate::canonical::fields::CanonField::canon(&$e, $cx)))
    };
    (@dump $cx:ident, $e:expr, $java:literal, countdown) => {
        Some(($java, $crate::canonical::fields::CanonField::canon(&$e, $cx)))
    };
    (@dump $cx:ident, $e:expr, $java:literal, fast_dependent) => {
        Some(($java, $crate::canonical::fields::CanonField::canon(&$e, $cx)))
    };
    (@dump $cx:ident, $e:expr, $java:literal, undeclared) => {
        None
    };
    (@dump $cx:ident, $e:expr, $java:literal, rust_only) => {
        None
    };
    (@perturb $e:expr) => {
        $crate::canonical::fields::CanonField::perturb(&mut $e);
    };
    (@perturb $e:expr, countdown) => {
        $crate::canonical::fields::CanonField::perturb(&mut $e);
    };
    (@perturb $e:expr, fast_dependent) => {
        $crate::canonical::fields::CanonField::perturb(&mut $e);
    };
    (@perturb $e:expr, undeclared) => {};
    (@perturb $e:expr, rust_only) => {};
    (@visit $e:expr, $v:ident) => {
        $crate::canonical::fields::CanonField::visit_cards(&$e, $v);
    };
    (@visit $e:expr, $v:ident, countdown) => {
        $crate::canonical::fields::CanonField::visit_cards(&$e, $v);
    };
    (@visit $e:expr, $v:ident, fast_dependent) => {
        $crate::canonical::fields::CanonField::visit_cards(&$e, $v);
    };
    (@visit $e:expr, $v:ident, undeclared) => {};
    (@visit $e:expr, $v:ident, rust_only) => {};
}

/// The declared entries of a `java_fields!` list (the `[undeclared]` and `[rust_only]` fields are
/// `None`), for its `DECLS` array's length.
pub const fn count_declared(opts: &[Option<FieldDecl>]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < opts.len() {
        if opts[i].is_some() {
            n += 1;
        }
        i += 1;
    }
    n
}

/// The declared entries of a `java_fields!` list, in order.
pub const fn compact_declared<const N: usize>(opts: &[Option<FieldDecl>]) -> [FieldDecl; N] {
    let mut out = [FieldDecl::new("", FieldType::Bool); N];
    let mut i = 0;
    let mut k = 0;
    while i < opts.len() {
        if let Some(d) = opts[i] {
            out[k] = d;
            k += 1;
        }
        i += 1;
    }
    out
}

java_fields! {
    /// The fields of a class without private instance fields.
    pub struct NoFields {}
}

/// One class of a content family's list (`powers::CLASSES`, …): its id, whether it is ported,
/// and its declared fields.
#[derive(Clone, Copy, Debug)]
pub struct ClassInfo<Id: 'static> {
    pub id: Id,
    pub ported: bool,
    pub fields: &'static [FieldDecl],
}

/// Every class the export declares, with its declaration: every class of the families' lists,
/// ported or not (so the export, and `fields_digest`, do not change as stubs are ported), every
/// action class of the two lists (`actions! { … }` and `leaf_action_classes! { … }`, through
/// `actions::class_decls`) and `vfx::class_decls`. The families' base classes that stay in core
/// (`EmptyOrbSlot`, `NeutralStance`) have no entry: both writers give their records `f: {}`
/// without one (`orbs::is_listed`, `stances::is_listed`).
pub fn all_classes() -> Vec<ClassDecl> {
    let mut v = Vec::new();
    for (name, fields, cosmetic, fast_dependent) in crate::actions::class_decls() {
        v.push(ClassDecl {
            name,
            kind: ClassKind::Action,
            cosmetic,
            fast_dependent,
            timing: None,
            fields,
        });
    }
    let mut content = |name: &'static str, kind: ClassKind, fields: &'static [FieldDecl]| {
        v.push(ClassDecl {
            name,
            kind,
            cosmetic: false,
            fast_dependent: false,
            timing: None,
            fields,
        });
    };
    for c in crate::monsters::CLASSES {
        content(c.id.java_class(), ClassKind::Monster, c.fields);
    }
    for c in crate::powers::CLASSES {
        content(c.id.java_class(), ClassKind::Power, c.fields);
    }
    for c in crate::relics::CLASSES {
        content(c.id.java_class(), ClassKind::Relic, c.fields);
    }
    for c in crate::cards::abstract_card::CLASSES {
        content(c.id.java_class(), ClassKind::Card, &[]);
    }
    for c in crate::potions::CLASSES {
        content(c.id.java_class(), ClassKind::Potion, c.fields);
    }
    for c in crate::events::CLASSES {
        content(c.id.java_class(), ClassKind::Event, c.fields);
    }
    for c in crate::orbs::CLASSES {
        content(c.id.java_class(), ClassKind::Orb, c.fields);
    }
    for c in crate::stances::CLASSES {
        content(c.id.java_class(), ClassKind::Stance, c.fields);
    }
    for (name, timing, fields) in crate::vfx::class_decls() {
        v.push(ClassDecl {
            name,
            kind: ClassKind::Effect,
            cosmetic: false,
            fast_dependent: false,
            timing: Some(timing),
            fields,
        });
    }
    v
}

/// The `canonical_fields.json` object (§13).
pub fn fields_json() -> Value {
    let mut classes = std::collections::BTreeMap::new();
    for c in all_classes() {
        let mut pairs = vec![
            ("kind", Value::str(c.kind.name())),
            (
                "fields",
                Value::Arr(c.fields.iter().map(|f| f.to_value()).collect()),
            ),
        ];
        if c.cosmetic {
            pairs.push(("cosmetic", Value::Bool(true)));
        }
        if c.fast_dependent {
            pairs.push(("fast_dependent", Value::Bool(true)));
        }
        if let Some(t) = c.timing {
            pairs.push(("timing", Value::str(t.name())));
        }
        let dup = classes.insert(c.name.to_string(), Value::obj(pairs));
        assert!(dup.is_none(), "class {} declared twice", c.name);
    }
    Value::obj([
        (
            "engine",
            Value::Str(format!(
                "{} {}",
                env!("CARGO_PKG_NAME"),
                env!("CARGO_PKG_VERSION")
            )),
        ),
        ("format", Value::Int(1)),
        ("classes", Value::Obj(classes)),
    ])
}

/// The FNV-1a-64 digest of the canonical bytes of [`fields_json`] (`prov.fields`).
pub fn fields_digest() -> u64 {
    fnv1a64(fields_json().to_canonical().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::java_fields! {
        /// A sample of every field type, with both flags.
        pub struct Sample {
            a: bool = "a",
            b: i32 = "b" [countdown],
            c: f32 = "c" [fast_dependent],
            d: Option<Creature> = "d",
            e: Option<CardRef> = "e",
        }
    }

    /// `java_fields!` declares the fields in order, with their canonical types and flags.
    #[test]
    fn java_fields_declares_in_order() {
        let decls: Vec<(&str, FieldType, bool, bool)> = Sample::DECLS
            .iter()
            .map(|d| (d.name, d.ty, d.countdown, d.fast_dependent))
            .collect();
        assert_eq!(
            decls,
            [
                ("a", FieldType::Bool, false, false),
                ("b", FieldType::Int, true, false),
                ("c", FieldType::Float, false, true),
                ("d", FieldType::Creature, false, false),
                ("e", FieldType::Card, false, false),
            ]
        );
        assert!(NoFields::DECLS.is_empty());
    }

    /// `perturb` changes every field that can change (a held card becomes none; none stays).
    #[test]
    fn perturb_changes_every_field() {
        let mut s = Sample {
            a: true,
            b: 7,
            c: 1.5,
            d: Some(Creature::Monster(MonRef(3))),
            e: Some(CardRef(9)),
        };
        let before = s.clone();
        s.perturb();
        assert_ne!(s.a, before.a);
        assert_ne!(s.b, before.b);
        assert_ne!(s.c, before.c);
        assert_eq!(s.d, Some(Creature::Monster(MonRef(4))));
        assert_eq!(s.e, None);
        s.perturb();
        assert_eq!(s.a, before.a);
        assert_eq!(s.b, before.b + 6);
        let mut n = NoFields {};
        n.perturb();
    }

    /// `visit_cards` (canonical traversal step 7) meets the `card` and `cards` fields' cards in
    /// declaration order and nothing else; a class without fields has none.
    #[test]
    fn visit_cards_meets_the_card_fields() {
        let s = Sample {
            a: true,
            b: 7,
            c: 1.5,
            d: Some(Creature::Monster(MonRef(3))),
            e: Some(CardRef(9)),
        };
        let mut seen = Vec::new();
        s.visit_cards(&mut |c| seen.push(c));
        assert_eq!(seen, vec![CardRef(9)]);
        let none = Sample { e: None, ..s };
        none.visit_cards(&mut |_| panic!("no card"));
        NoFields {}.visit_cards(&mut |_| panic!("no card"));
        let mut seen = Vec::new();
        vec![CardRef(2), CardRef(1)].visit_cards(&mut |c| seen.push(c));
        assert_eq!(seen, vec![CardRef(2), CardRef(1)]);
    }

    /// `creature_map` (`TheCollector.enemySlots`): `put` adds or replaces a key's entry, `iter`
    /// is `entrySet()`'s ascending key order, an absent key is `None`; `perturb` flips key 1's
    /// entry.
    #[test]
    fn creature_map() {
        let mut m = CreatureMap::default();
        assert_eq!(m.iter().count(), 0);
        m.put(2, MonRef(5));
        m.put(1, MonRef(4));
        assert_eq!(
            m.iter().collect::<Vec<_>>(),
            vec![(1, MonRef(4)), (2, MonRef(5))]
        );
        m.put(2, MonRef(9));
        assert_eq!((m.get(0), m.get(2)), (None, Some(MonRef(9))));
        assert_eq!(<CreatureMap as CanonField>::TY.name(), "creature_map");
        m.perturb();
        assert_eq!(m.get(1), None);
        m.perturb();
        assert_eq!(m.get(1), Some(MonRef(0)));
    }

    /// The orb and stance field types: their names, and `perturb` changing each holder (an orb
    /// field between null and an empty slot, a slot list by one slot, a stance to another id, a
    /// nullable stance between null and Neutral).
    #[test]
    fn orb_and_stance_field_types() {
        use crate::generated::ids::StanceId;
        use crate::orbs::{MAX_ORBS, Orb, OrbSlots};
        assert_eq!(<Option<Orb> as CanonField>::TY.name(), "orb");
        assert_eq!(<OrbSlots as CanonField>::TY.name(), "orbs");
        assert_eq!(<StanceId as CanonField>::TY.name(), "stance");
        assert_eq!(<Option<StanceId> as CanonField>::TY.name(), "stance");
        assert_eq!(
            (ClassKind::Orb.name(), ClassKind::Stance.name()),
            ("orb", "stance")
        );
        let mut o: Option<Orb> = None;
        o.perturb();
        assert_eq!(o, Some(Orb::EMPTY));
        o.perturb();
        assert_eq!(o, None);
        let mut slots = OrbSlots::new();
        slots.perturb();
        assert_eq!(slots.len(), 1);
        for _ in 1..MAX_ORBS {
            slots.perturb();
        }
        assert_eq!(slots.len(), MAX_ORBS);
        slots.perturb();
        assert_eq!(slots.len(), MAX_ORBS - 1);
        for id in StanceId::ALL {
            let mut s = id;
            s.perturb();
            assert_ne!(s, id);
        }
        let mut n: Option<StanceId> = None;
        n.perturb();
        assert_eq!(n, Some(StanceId::Neutral));
        n.perturb();
        assert_eq!(n, None);
    }

    /// A key the array cannot hold panics rather than aliasing another.
    #[test]
    #[should_panic(expected = "CreatureMap: key 3 outside 0..3")]
    fn creature_map_key_out_of_range() {
        CreatureMap::default().put(3, MonRef(1));
    }
}
