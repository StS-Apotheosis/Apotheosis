//! Java: com/megacrit/cardcrawl/powers/AbstractPower.java — the power object, the per-combat
//! power arena, the class trait ([`PowerClass`]: one method per overridable hook, whose default
//! is the ported base body) and one dispatcher per hook.
//!
//! **Adding a class** is its file (`impl PowerClass for …`), its `pub mod` line and its line in
//! [`power_classes!`]'s list below; the list derives everything else (the [`PowerData`] variant,
//! [`is_implemented`], every dispatcher's arm, the declared fields and their dump).
//!
//! **Identity.** Java actions hold power *objects* (`ReducePowerAction.powerInstance`,
//! `RemoveSpecificPowerAction.powerInstance`, `ApplyPowerAction.powerToApply`) and test list
//! membership by identity (`powers.contains(instance)`). Every power object therefore lives in a
//! per-combat, append-only [`PowerArena`] and creatures hold [`PowerRef`]s in list order. The
//! arena is cleared where Java clears the player's powers before a combat (`resetPlayer`).

pub mod abstract_power;
pub mod accuracy_power;
pub mod after_image_power;
pub mod amplify_power;
pub mod anger_power;
pub mod angry_power;
pub mod artifact_power;
pub mod back_attack_power;
pub mod barricade_power;
pub mod battle_hymn_power;
pub mod beat_of_death_power;
pub mod berserk_power;
pub mod bias_power;
pub mod block_return_power;
pub mod blur_power;
pub mod brutality_power;
pub mod buffer_power;
pub mod burst_power;
pub mod choke_power;
pub mod collect_power;
pub mod combust_power;
pub mod confusion_power;
pub mod constricted_power;
pub mod corpse_explosion_power;
pub mod corruption_power;
pub mod creative_ai_power;
pub mod curiosity_power;
pub mod curl_up_power;
pub mod dark_embrace_power;
pub mod demon_form_power;
pub mod deva_power;
pub mod devotion_power;
pub mod dexterity_power;
pub mod double_damage_power;
pub mod double_tap_power;
pub mod draw_card_next_turn_power;
pub mod draw_power;
pub mod draw_reduction_power;
pub mod duplication_power;
pub mod echo_power;
pub mod electro_power;
pub mod end_turn_death_power;
pub mod energized_blue_power;
pub mod energized_power;
pub mod energy_down_power;
pub mod entangle_power;
pub mod envenom_power;
pub mod equilibrium_power;
pub mod establishment_power;
pub mod evolve_power;
pub mod explosive_power;
pub mod fading_power;
pub mod feel_no_pain_power;
pub mod fire_breathing_power;
pub mod flame_barrier_power;
pub mod flight_power;
pub mod focus_power;
pub mod foresight_power;
pub mod frail_power;
pub mod free_attack_power;
pub mod gain_strength_power;
pub mod generic_strength_up_power;
pub mod heatsink_power;
pub mod hello_power;
pub mod hex_power;
pub mod infinite_blades_power;
pub mod intangible_player_power;
pub mod intangible_power;
pub mod invincible_power;
pub mod juggernaut_power;
pub mod like_water_power;
pub mod lock_on_power;
pub mod loop_power;
pub mod lose_dexterity_power;
pub mod lose_strength_power;
pub mod magnetism_power;
pub mod malleable_power;
pub mod mantra_power;
pub mod mark_power;
pub mod master_reality_power;
pub mod mayhem_power;
pub mod mental_fortress_power;
pub mod metallicize_power;
pub mod minion_power;
pub mod mode_shift_power;
pub mod next_turn_block_power;
pub mod nightmare_power;
pub mod nirvana_power;
pub mod no_block_power;
pub mod no_draw_power;
pub mod noxious_fumes_power;
pub mod omega_power;
pub mod painful_stabs_power;
pub mod panache_power;
pub mod pen_nib_power;
pub mod phantasmal_power;
pub mod plated_armor_power;
pub mod poison_power;
pub mod rage_power;
pub mod reactive_power;
pub mod rebound_power;
pub mod regen_power;
pub mod regenerate_monster_power;
pub mod regrow_power;
pub mod repair_power;
pub mod retain_card_power;
pub mod ritual_power;
pub mod rupture_power;
pub mod rushdown_power;
pub mod sadistic_power;
pub mod sharp_hide_power;
pub mod shifting_power;
pub mod slow_power;
pub mod split_power;
pub mod spore_cloud_power;
pub mod stasis_power;
pub mod static_discharge_power;
pub mod storm_power;
pub mod strength_power;
pub mod study_power;
pub mod surrounded_power;
pub mod the_bomb_power;
pub mod thievery_power;
pub mod thorns_power;
pub mod thousand_cuts_power;
pub mod time_warp_power;
pub mod tools_of_the_trade_power;
pub mod unawakened_power;
pub mod vigor_power;
pub mod vulnerable_power;
pub mod wave_of_the_hand_power;
pub mod weak_power;
pub mod wraith_form_power;
pub mod wrath_next_turn_power;

use std::ops::{Index, IndexMut};

use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{ClassInfo, JavaFields, NoFields};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::{PowerId, StanceId};
use crate::monsters::MonRef;

/// A power object of the current combat (a handle into [`PowerArena`], never reused within an
/// episode; Java `==`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct PowerRef(pub u32);

/// The logic fields of one `AbstractPower` object (J:powers/AbstractPower.java:47-57) plus its
/// class's private fields ([`PowerData`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Power {
    pub id: PowerId,
    pub owner: Creature,
    pub amount: i32,
    pub priority: i32,
    pub ty: PowerType,
    pub is_turn_based: bool,
    pub is_post_action_power: bool,
    pub can_go_negative: bool,
    pub data: PowerData,
}

impl Power {
    /// The `AbstractPower` field initialisers (J:powers/AbstractPower.java:52-57).
    pub fn base(id: PowerId, owner: Creature) -> Self {
        Power {
            id,
            owner,
            amount: -1,
            priority: 5,
            ty: PowerType::Buff,
            is_turn_based: false,
            is_post_action_power: false,
            can_go_negative: false,
            data: PowerData::None,
        }
    }

    /// The Java class name under `com.megacrit.cardcrawl` (protocol.md §8).
    pub fn java_class(&self) -> &'static str {
        self.id.java_class()
    }
}

/// `a.ID.equals(b.ID)` for two power objects (ApplyPowerAction's stacking test,
/// J:actions/common/ApplyPowerAction.java:159): their ids are equal, except that a
/// TheBombPower's id is `"TheBomb" + bombIdOffset`, a JVM-global counter every constructor
/// increments (J:powers/TheBombPower.java:22-23), so a bomb's id equals only its own object's.
pub fn java_id_equals(g: &Game, a: PowerRef, b: PowerRef) -> bool {
    let id = g.powers[a].id;
    id == g.powers[b].id && (id != PowerId::TheBomb || a == b)
}

/// A power class's constructor `new XPower(owner, amount)`, as a value. Core code may not name
/// a power class (the leaf-reference lint, `xtask/src/impact.rs`), so a core action whose Java
/// builds a specific power takes its constructor from the leaf class that queues it
/// (`LimitBreakAction` and `SpotWeaknessAction` get `strength_power::new` from their cards;
/// docs/PORTING.md). It is called where Java calls the constructor, with the same arguments.
/// Equality is the function's identity ([`std::ptr::fn_addr_eq`]); `Debug` omits the address,
/// which differs between builds.
#[derive(Clone, Copy)]
pub struct PowerCtor(pub fn(Creature, i32) -> Power);

impl PowerCtor {
    /// `new XPower(owner, amount)`.
    pub fn call(self, owner: Creature, amount: i32) -> Power {
        (self.0)(owner, amount)
    }
}

impl PartialEq for PowerCtor {
    fn eq(&self, o: &Self) -> bool {
        std::ptr::fn_addr_eq(self.0, o.0)
    }
}

impl std::fmt::Debug for PowerCtor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PowerCtor")
    }
}

/// [`PowerCtor`]'s rule for a power class whose constructor takes a card,
/// `new XPower(owner, card)`: StasisPower, which ApplyStasisAction builds with the card it took
/// (J:actions/unique/ApplyStasisAction.java:72); the Bronze Orb passes the constructor in.
#[derive(Clone, Copy)]
pub struct PowerCardCtor(pub fn(Creature, CardRef) -> Power);

impl PowerCardCtor {
    /// `new XPower(owner, card)`.
    pub fn call(self, owner: Creature, card: CardRef) -> Power {
        (self.0)(owner, card)
    }
}

impl PartialEq for PowerCardCtor {
    fn eq(&self, o: &Self) -> bool {
        std::ptr::fn_addr_eq(self.0, o.0)
    }
}

impl std::fmt::Debug for PowerCardCtor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PowerCardCtor")
    }
}

/// Every power object of the current combat, append-only. Like [`crate::cards::CardArena`],
/// the handles continue across combats (`base`), so a stale [`PowerRef`] panics on use.
#[derive(Debug, PartialEq)]
pub struct PowerArena {
    /// The handle of `slots[0]`.
    pub base: u32,
    pub slots: Vec<Power>,
}

crate::clone_fields!(PowerArena { base, slots });

impl Default for PowerArena {
    fn default() -> Self {
        PowerArena {
            base: 0,
            // Every ApplyPowerAction constructs a power object: reserved so that the decision
            // path grows the arena only by amortised doubling (DESIGN §11). 128 keeps the env's
            // long episodes (a new Game each) within M1 plan E8's growth bound per encounter
            // (sts-env tests/it/sts_alloc.rs): at 32, 3 Cultists regrew the arena almost every episode.
            slots: Vec::with_capacity(128),
        }
    }
}

impl PowerArena {
    pub fn alloc(&mut self, p: Power) -> PowerRef {
        let r = PowerRef(self.base + self.slots.len() as u32);
        self.slots.push(p);
        r
    }

    /// Whether `r` is a power of the current combat (a handle a group kept past its room's
    /// end is not: indexing it panics).
    pub fn holds(&self, r: PowerRef) -> bool {
        r.0.checked_sub(self.base)
            .is_some_and(|i| (i as usize) < self.slots.len())
    }

    /// Ends the combat's powers: later handles start after the last one.
    pub fn clear(&mut self) {
        self.base += self.slots.len() as u32;
        self.slots.clear();
    }

    fn slot(&self, r: PowerRef) -> usize {
        match r.0.checked_sub(self.base) {
            Some(i) => i as usize,
            None => panic!(
                "stale {r:?}: a power of an earlier combat (arena base {})",
                self.base
            ),
        }
    }
}

impl Index<PowerRef> for PowerArena {
    type Output = Power;
    fn index(&self, r: PowerRef) -> &Power {
        &self.slots[self.slot(r)]
    }
}

impl IndexMut<PowerRef> for PowerArena {
    fn index_mut(&mut self, r: PowerRef) -> &mut Power {
        let i = self.slot(r);
        &mut self.slots[i]
    }
}

/// Implemented by [`power_classes!`] for the classes of its list, so a class file without its
/// line there does not compile.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not in the list of `power_classes!`",
    label = "add `PowerId::… => module::{Self}` to the list in powers/mod.rs",
    note = "registering a class is its `pub mod` line and its line in the family's list"
)]
pub trait Registered {}

/// One power class: `AbstractPower`'s overridable methods that have a ported call site. Each
/// default is the base body (J:powers/AbstractPower.java); a class overrides what its Java class
/// overrides. The constructor and private helpers are free functions of the class's module.
pub trait PowerClass: Registered {
    /// Content registration: whether the class and everything it creates (powers, cards,
    /// actions) is ported. Specs and masks refuse content whose class is not.
    const PORTED: bool;
    /// The class's private instance fields ([`java_fields!`](crate::java_fields)), or
    /// [`NoFields`].
    type Fields: JavaFields;

    /// Not Java: the class's constructor, `new XPower(owner, amount)` (a class whose constructor
    /// takes no amount ignores it), for core code that builds a power of a fixed class by its id:
    /// the burning elite's buff (`MonsterRoomElite.applyEmeraldEliteBuff`,
    /// J:rooms/MonsterRoomElite.java:28-55: Strength, Metallicize, RegenerateMonster) and Act 4's
    /// Back Attack (`AbstractMonster.applyBackAttack`). Core code may not name a power class (the
    /// leaf-reference lint), so the class offers its constructor as a [`PowerCtor`], as a card
    /// passes one to a core action; `None` for every other class.
    fn ctor() -> Option<PowerCtor> {
        None
    }

    /// `atDamageGive(damage, type)` (:221-223).
    fn at_damage_give(_g: &Game, _p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        abstract_power::at_damage_give(damage, ty)
    }

    /// `atDamageReceive(damage, type)` (:233-235).
    fn at_damage_receive(_g: &Game, _p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        abstract_power::at_damage_receive(damage, ty)
    }

    /// `atDamageFinalGive(damage, type)` (:225-227).
    fn at_damage_final_give(_g: &Game, _p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        abstract_power::at_damage_final_give(damage, ty)
    }

    /// `atDamageFinalReceive(damage, type)` (:229-231).
    fn at_damage_final_receive(_g: &Game, _p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        abstract_power::at_damage_final_receive(damage, ty)
    }

    /// `modifyBlock(blockAmount, card)` → `modifyBlock(blockAmount)` (:338-344).
    fn modify_block(_g: &Game, _p: PowerRef, block: f32, _card: CardRef) -> f32 {
        abstract_power::modify_block(block)
    }

    /// `modifyBlockLast(blockAmount)`.
    fn modify_block_last(_g: &Game, _p: PowerRef, block: f32) -> f32 {
        block
    }

    /// `onGainedBlock(float)`.
    fn on_gained_block(_g: &mut Game, _p: PowerRef, _block: f32) {}

    /// `onPlayerGainedBlock(float)` (:353-355): the base returns `MathUtils.floor(blockAmount)`.
    fn on_player_gained_block(_g: &mut Game, _p: PowerRef, block: f32) -> i32 {
        abstract_power::on_player_gained_block_f(block)
    }

    /// `onHeal(healAmount)`.
    fn on_heal(_g: &mut Game, _p: PowerRef, heal: i32) -> i32 {
        heal
    }

    /// `onAttackToChangeDamage(info, damageAmount)`.
    fn on_attack_to_change_damage(_g: &mut Game, _p: PowerRef, _info: &DamageInfo, d: i32) -> i32 {
        d
    }

    /// `onAttackedToChangeDamage(info, damageAmount)`.
    fn on_attacked_to_change_damage(
        _g: &mut Game,
        _p: PowerRef,
        _info: &DamageInfo,
        d: i32,
    ) -> i32 {
        d
    }

    /// `onAttack(info, damageAmount, target)`.
    fn on_attack(_g: &mut Game, _p: PowerRef, _info: &DamageInfo, _d: i32, _target: Creature) {}

    /// `wasHPLost(info, damageAmount)`.
    fn was_hp_lost(_g: &mut Game, _p: PowerRef, _info: &DamageInfo, _d: i32) {}

    /// `onAttacked(info, damageAmount)`.
    fn on_attacked(_g: &mut Game, _p: PowerRef, _info: &DamageInfo, d: i32) -> i32 {
        d
    }

    /// `onLoseHp(damageAmount)`.
    fn on_lose_hp(_g: &mut Game, _p: PowerRef, d: i32) -> i32 {
        d
    }

    /// `onInflictDamage(info, damageAmount, target)`.
    fn on_inflict_damage(
        _g: &mut Game,
        _p: PowerRef,
        _info: &DamageInfo,
        _d: i32,
        _target: Creature,
    ) {
    }

    /// `onDeath()`.
    fn on_death(_g: &mut Game, _p: PowerRef) {}

    /// `atStartOfTurn()`.
    fn at_start_of_turn(_g: &mut Game, _p: PowerRef) {}

    /// `duringTurn()`.
    fn during_turn(_g: &mut Game, _p: PowerRef) {}

    /// `atStartOfTurnPostDraw()`.
    fn at_start_of_turn_post_draw(_g: &mut Game, _p: PowerRef) {}

    /// `atEndOfTurn(isPlayer)`.
    fn at_end_of_turn(_g: &mut Game, _p: PowerRef, _is_player: bool) {}

    /// `atEndOfTurnPreEndTurnCards(isPlayer)`.
    fn at_end_of_turn_pre_end_turn_cards(_g: &mut Game, _p: PowerRef, _is_player: bool) {}

    /// `atEndOfRound()`.
    fn at_end_of_round(_g: &mut Game, _p: PowerRef) {}

    /// `onScry()` (:271-272), from `ScryAction` for the player's powers
    /// (J:actions/utility/ScryAction.java:35-37).
    fn on_scry(_g: &mut Game, _p: PowerRef) {}

    /// `triggerMarks(card)` (:320-321), from `TriggerMarksAction` for every monster's powers
    /// (J:actions/watcher/TriggerMarksAction.java:18-22).
    fn trigger_marks(_g: &mut Game, _p: PowerRef, _card: CardRef) {}

    // The scaffold copies a hook's signature into a stub that imports only its family's own
    // names, and its parameter rewrite mangles a `path::` (tools/scaffold/scaffold.py
    // `undoc_params`): the type's path is spelled out with spaces, which survive both and which
    // `cargo fmt` closes in the stub. Hence `rustfmt::skip` here.
    #[rustfmt::skip]
    /// `onChangeStance(oldStance, newStance)` (:335-336), from `ChangeStanceAction` for the
    /// player's powers, before the stance changes (J:actions/watcher/ChangeStanceAction.java:
    /// 39-41). A stance object is its id (`stances`).
    fn on_change_stance(_g: &mut Game, _p: PowerRef, _old_stance: crate :: generated :: ids :: StanceId, _new_stance: crate :: generated :: ids :: StanceId) {}

    /// `onPlayCard(card, m)`.
    fn on_play_card(_g: &mut Game, _p: PowerRef, _card: CardRef, _m: Option<MonRef>) {}

    /// `onUseCard(card, action)`: `action` is the `UseCardAction` under construction (its
    /// constructor runs the hooks, J:actions/utility/UseCardAction.java:31-35, 61-67), whose
    /// `exhaustCard` and `target` a hook may read or write.
    fn on_use_card(_g: &mut Game, _p: PowerRef, _card: CardRef, _action: &mut UseCardAction) {}

    /// `onAfterUseCard(card, action)`: `action` is the running `UseCardAction`
    /// (J:actions/utility/UseCardAction.java:84-98), whose `reboundCard` a hook may set
    /// (ReboundPower, J:powers/ReboundPower.java:45).
    fn on_after_use_card(_g: &mut Game, _p: PowerRef, _card: CardRef, _action: &mut UseCardAction) {
    }

    /// `onAfterCardPlayed(usedCard)`.
    fn on_after_card_played(_g: &mut Game, _p: PowerRef, _card: CardRef) {}

    /// `onCardDraw(card)`.
    fn on_card_draw(_g: &mut Game, _p: PowerRef, _card: CardRef) {}

    /// `onDrawOrDiscard()`.
    fn on_draw_or_discard(_g: &mut Game, _p: PowerRef) {}

    /// `onEnergyRecharge()`.
    fn on_energy_recharge(_g: &mut Game, _p: PowerRef) {}

    /// `onApplyPower(power, target, source)`.
    fn on_apply_power(
        _g: &mut Game,
        _p: PowerRef,
        _power: PowerRef,
        _target: Creature,
        _source: Creature,
    ) {
    }

    /// `onVictory()`.
    fn on_victory(_g: &mut Game, _p: PowerRef) {}

    /// `onExhaust(card)`.
    fn on_exhaust(_g: &mut Game, _p: PowerRef, _card: CardRef) {}

    /// `canPlayCard(card)`.
    fn can_play_card(_g: &Game, _p: PowerRef, _card: CardRef) -> bool {
        true
    }

    /// `onRemove()` (:364).
    fn on_remove(_g: &mut Game, _p: PowerRef) {}

    /// `onSpecificTrigger()` (:317-318).
    fn on_specific_trigger(_g: &mut Game, _p: PowerRef) {}

    /// `onInitialApplication()`.
    fn on_initial_application(_g: &mut Game, _p: PowerRef) {}

    /// `stackPower(stackAmount)` (:143-150).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        abstract_power::stack_power(g, p, amount);
    }

    /// `reducePower(reduceAmount)` (:152-160).
    fn reduce_power(g: &mut Game, p: PowerRef, amount: i32) {
        abstract_power::reduce_power(g, p, amount);
    }

    /// `updateDescription()`: text only, except where a class also writes logic fields (Strength
    /// sets `type` from the sign of `amount`).
    fn update_description(_g: &mut Game, _p: PowerRef) {}
}

/// `AbstractPower` itself: the base bodies, for a power whose class is not in the list.
pub struct Base;

impl Registered for Base {}

impl PowerClass for Base {
    const PORTED: bool = false;
    type Fields = NoFields;
}

/// The list of power classes. From each line `PowerId::X => module::Class` it derives: a
/// compile-time check that `module::ID` is `PowerId::X`; [`Registered`] for the class; the [`PowerData`] variant `X` holding the class's fields, and
/// the class's accessors `Class::f(g, p)` and `Class::f_mut(g, p)`; the class's row in
/// [`CLASSES`] (so its declared fields are in `canonical_fields.json`) and its arms in
/// [`is_implemented`], [`dump_f`] and, through `power_dispatch!`, in every dispatcher below.
macro_rules! power_classes {
    ($( PowerId::$id:ident => $m:ident :: $t:ident ),* $(,)?) => {
        power_classes! { @emit ($) $( $id [$m::$t] ($m) )* }
    };
    (@emit ($d:tt) $( $id:ident [$t:ty] ($($seg:ident)::+) )*) => {
        $( const _: () = assert!(
            matches!($($seg)::+::ID, PowerId::$id),
            concat!("the class list pairs ", stringify!($id), " with a module whose ID differs")
        ); )*
        $( impl Registered for $t {} )*

        /// The private fields of a power object (canonical `f`): the variant of its class.
        /// [`Power::base`] starts at `None`; the constructor of a class with fields sets its
        /// variant.
        #[derive(Clone, Debug, PartialEq)]
        pub enum PowerData {
            None,
            $( $id(<$t as PowerClass>::Fields), )*
        }

        $(
            impl $t {
                /// This class's fields of the power object `p`.
                #[allow(dead_code)]
                pub fn f(g: &Game, p: PowerRef) -> &<$t as PowerClass>::Fields {
                    match &g.powers[p].data {
                        PowerData::$id(f) => f,
                        other => unreachable!(
                            concat!(stringify!($id), " power without its fields: {:?}"),
                            other
                        ),
                    }
                }

                /// This class's fields of the power object `p`, to write.
                #[allow(dead_code)]
                pub fn f_mut(g: &mut Game, p: PowerRef) -> &mut <$t as PowerClass>::Fields {
                    match &mut g.powers[p].data {
                        PowerData::$id(f) => f,
                        other => unreachable!(
                            concat!(stringify!($id), " power without its fields: {:?}"),
                            other
                        ),
                    }
                }
            }
        )*

        /// Every class of the list, in list order.
        pub const CLASSES: &[ClassInfo<PowerId>] = &[
            $( ClassInfo {
                id: PowerId::$id,
                ported: <$t as PowerClass>::PORTED,
                fields: <<$t as PowerClass>::Fields as JavaFields>::DECLS,
            }, )*
        ];

        /// Whether the engine implements a power class (content gate for specs and the
        /// manifest): its [`PowerClass::PORTED`].
        pub fn is_implemented(id: PowerId) -> bool {
            match id {
                $( PowerId::$id => <$t as PowerClass>::PORTED, )*
                _ => false,
            }
        }

        /// The declared private fields of a power class (none for a class outside the list).
        pub fn declared_fields(id: PowerId) -> &'static [crate::canonical::fields::FieldDecl] {
            match id {
                $( PowerId::$id => <<$t as PowerClass>::Fields as JavaFields>::DECLS, )*
                _ => &[],
            }
        }

        /// The canonical `f` object of a power's private fields.
        pub fn dump_f(d: &PowerData, cx: &DumpCx<'_>) -> Value {
            match d {
                PowerData::None => Value::obj::<&str>([]),
                $( PowerData::$id(f) => f.dump(cx), )*
            }
        }

        /// The private fields of a power of class `id` from its canonical `f` object
        /// ([`JavaFields::load`]; the state reader, `crate::canonical::load`): `None` for a
        /// class that declares none, as [`Power::base`] leaves it.
        pub fn load_f(
            id: PowerId,
            f: &Value,
            cx: &crate::canonical::load::LoadCx<'_>,
        ) -> Result<PowerData, crate::canonical::load::LoadError> {
            match id {
                $( PowerId::$id => Ok(
                    if <<$t as PowerClass>::Fields as JavaFields>::DECLS.is_empty() {
                        PowerData::None
                    } else {
                        PowerData::$id(<<$t as PowerClass>::Fields as JavaFields>::load(f, cx)?)
                    }
                ), )*
                _ => Ok(PowerData::None),
            }
        }

        /// The card objects a power's private fields hold ([`JavaFields::visit_cards`];
        /// canonical traversal steps 4 and 7).
        pub fn visit_f_cards(d: &PowerData, v: &mut dyn FnMut(crate::cards::CardRef)) {
            match d {
                PowerData::None => {}
                $( PowerData::$id(f) => f.visit_cards(v), )*
            }
        }

        /// Changes every private field ([`JavaFields::perturb`]; for the env's
        /// non-interference tests).
        pub fn perturb_f(d: &mut PowerData) {
            match d {
                PowerData::None => {}
                $( PowerData::$id(f) => f.perturb(), )*
            }
        }

        /// Whether `d` is a value a power of class `id` may hold: `None` for a class without
        /// fields (or outside the list), its own variant otherwise.
        pub fn data_matches(id: PowerId, d: &PowerData) -> bool {
            match d {
                PowerData::None => declared_fields(id).is_empty(),
                $( PowerData::$id(_) => id == PowerId::$id, )*
            }
        }

        /// `power_dispatch!(id => hook(args…))`: calls `hook` of the class of `id` (the base
        /// bodies for an id outside the list).
        macro_rules! power_dispatch {
            ($d idv:expr => $d hook:ident ( $d ( $d a:expr ),* )) => {
                match $d idv {
                    $( PowerId::$id => <$t as PowerClass>::$d hook( $d ( $d a ),* ), )*
                    _ => <Base as PowerClass>::$d hook( $d ( $d a ),* ),
                }
            };
        }
    };
}

power_classes! {
    PowerId::Accuracy => accuracy_power::AccuracyPower,
    PowerId::Adaptation => rushdown_power::RushdownPower,
    PowerId::AfterImage => after_image_power::AfterImagePower,
    PowerId::Amplify => amplify_power::AmplifyPower,
    PowerId::Anger => anger_power::AngerPower,
    PowerId::Angry => angry_power::AngryPower,
    PowerId::Artifact => artifact_power::ArtifactPower,
    PowerId::BackAttack => back_attack_power::BackAttackPower,
    PowerId::Barricade => barricade_power::BarricadePower,
    PowerId::BattleHymn => battle_hymn_power::BattleHymnPower,
    PowerId::BeatOfDeath => beat_of_death_power::BeatOfDeathPower,
    PowerId::Berserk => berserk_power::BerserkPower,
    PowerId::Bias => bias_power::BiasPower,
    PowerId::BlockReturnPower => block_return_power::BlockReturnPower,
    PowerId::Blur => blur_power::BlurPower,
    PowerId::Brutality => brutality_power::BrutalityPower,
    PowerId::Buffer => buffer_power::BufferPower,
    PowerId::Burst => burst_power::BurstPower,
    PowerId::Choked => choke_power::ChokePower,
    PowerId::Collect => collect_power::CollectPower,
    PowerId::Combust => combust_power::CombustPower,
    PowerId::Compulsive => reactive_power::ReactivePower,
    PowerId::Confusion => confusion_power::ConfusionPower,
    PowerId::Constricted => constricted_power::ConstrictedPower,
    PowerId::Controlled => mental_fortress_power::MentalFortressPower,
    PowerId::CorpseExplosionPower => corpse_explosion_power::CorpseExplosionPower,
    PowerId::Corruption => corruption_power::CorruptionPower,
    PowerId::CreativeAI => creative_ai_power::CreativeAIPower,
    PowerId::Curiosity => curiosity_power::CuriosityPower,
    PowerId::CurlUp => curl_up_power::CurlUpPower,
    PowerId::DarkEmbrace => dark_embrace_power::DarkEmbracePower,
    PowerId::DemonForm => demon_form_power::DemonFormPower,
    PowerId::DevaForm => deva_power::DevaPower,
    PowerId::DevotionPower => devotion_power::DevotionPower,
    PowerId::DexLoss => lose_dexterity_power::LoseDexterityPower,
    PowerId::Dexterity => dexterity_power::DexterityPower,
    PowerId::DoubleDamage => double_damage_power::DoubleDamagePower,
    PowerId::DoubleTap => double_tap_power::DoubleTapPower,
    PowerId::Draw => draw_power::DrawPower,
    PowerId::DrawCard => draw_card_next_turn_power::DrawCardNextTurnPower,
    PowerId::DrawReduction => draw_reduction_power::DrawReductionPower,
    PowerId::DuplicationPower => duplication_power::DuplicationPower,
    PowerId::EchoForm => echo_power::EchoPower,
    PowerId::Electro => electro_power::ElectroPower,
    PowerId::EndTurnDeath => end_turn_death_power::EndTurnDeathPower,
    PowerId::Energized => energized_power::EnergizedPower,
    PowerId::EnergizedBlue => energized_blue_power::EnergizedBluePower,
    PowerId::EnergyDownPower => energy_down_power::EnergyDownPower,
    PowerId::Entangled => entangle_power::EntanglePower,
    PowerId::Envenom => envenom_power::EnvenomPower,
    PowerId::Equilibrium => equilibrium_power::EquilibriumPower,
    PowerId::EstablishmentPower => establishment_power::EstablishmentPower,
    PowerId::Evolve => evolve_power::EvolvePower,
    PowerId::Explosive => explosive_power::ExplosivePower,
    PowerId::Fading => fading_power::FadingPower,
    PowerId::FeelNoPain => feel_no_pain_power::FeelNoPainPower,
    PowerId::FireBreathing => fire_breathing_power::FireBreathingPower,
    PowerId::FlameBarrier => flame_barrier_power::FlameBarrierPower,
    PowerId::Flex => lose_strength_power::LoseStrengthPower,
    PowerId::Flight => flight_power::FlightPower,
    PowerId::Focus => focus_power::FocusPower,
    PowerId::Frail => frail_power::FrailPower,
    PowerId::FreeAttackPower => free_attack_power::FreeAttackPower,
    PowerId::GenericStrengthUpPower => generic_strength_up_power::GenericStrengthUpPower,
    PowerId::Heatsink => heatsink_power::HeatsinkPower,
    PowerId::Hello => hello_power::HelloPower,
    PowerId::Hex => hex_power::HexPower,
    PowerId::InfiniteBlades => infinite_blades_power::InfiniteBladesPower,
    PowerId::Intangible => intangible_power::IntangiblePower,
    PowerId::IntangiblePlayer => intangible_player_power::IntangiblePlayerPower,
    PowerId::Invincible => invincible_power::InvinciblePower,
    PowerId::Juggernaut => juggernaut_power::JuggernautPower,
    PowerId::LifeLink => regrow_power::RegrowPower,
    PowerId::LikeWaterPower => like_water_power::LikeWaterPower,
    PowerId::Lockon => lock_on_power::LockOnPower,
    PowerId::Loop => loop_power::LoopPower,
    PowerId::Magnetism => magnetism_power::MagnetismPower,
    PowerId::Malleable => malleable_power::MalleablePower,
    PowerId::Mantra => mantra_power::MantraPower,
    PowerId::MasterRealityPower => master_reality_power::MasterRealityPower,
    PowerId::Mayhem => mayhem_power::MayhemPower,
    PowerId::Metallicize => metallicize_power::MetallicizePower,
    PowerId::Minion => minion_power::MinionPower,
    PowerId::ModeShift => mode_shift_power::ModeShiftPower,
    PowerId::NextTurnBlock => next_turn_block_power::NextTurnBlockPower,
    PowerId::NightTerror => nightmare_power::NightmarePower,
    PowerId::Nirvana => nirvana_power::NirvanaPower,
    PowerId::NoBlockPower => no_block_power::NoBlockPower,
    PowerId::NoDraw => no_draw_power::NoDrawPower,
    PowerId::NoxiousFumes => noxious_fumes_power::NoxiousFumesPower,
    PowerId::OmegaPower => omega_power::OmegaPower,
    PowerId::PainfulStabs => painful_stabs_power::PainfulStabsPower,
    PowerId::Panache => panache_power::PanachePower,
    PowerId::PathToVictoryPower => mark_power::MarkPower,
    PowerId::PenNib => pen_nib_power::PenNibPower,
    PowerId::Phantasmal => phantasmal_power::PhantasmalPower,
    PowerId::PlatedArmor => plated_armor_power::PlatedArmorPower,
    PowerId::Poison => poison_power::PoisonPower,
    PowerId::Rage => rage_power::RagePower,
    PowerId::Rebound => rebound_power::ReboundPower,
    PowerId::Regenerate => regenerate_monster_power::RegenerateMonsterPower,
    PowerId::Regeneration => regen_power::RegenPower,
    PowerId::Repair => repair_power::RepairPower,
    PowerId::RetainCards => retain_card_power::RetainCardPower,
    PowerId::Ritual => ritual_power::RitualPower,
    PowerId::Rupture => rupture_power::RupturePower,
    PowerId::Sadistic => sadistic_power::SadisticPower,
    PowerId::Shackled => gain_strength_power::GainStrengthPower,
    PowerId::SharpHide => sharp_hide_power::SharpHidePower,
    PowerId::Shifting => shifting_power::ShiftingPower,
    PowerId::Slow => slow_power::SlowPower,
    PowerId::Split => split_power::SplitPower,
    PowerId::SporeCloud => spore_cloud_power::SporeCloudPower,
    PowerId::Stasis => stasis_power::StasisPower,
    PowerId::StaticDischarge => static_discharge_power::StaticDischargePower,
    PowerId::Storm => storm_power::StormPower,
    PowerId::Strength => strength_power::StrengthPower,
    PowerId::Study => study_power::StudyPower,
    PowerId::Surrounded => surrounded_power::SurroundedPower,
    PowerId::TheBomb => the_bomb_power::TheBombPower,
    PowerId::Thievery => thievery_power::ThieveryPower,
    PowerId::Thorns => thorns_power::ThornsPower,
    PowerId::ThousandCuts => thousand_cuts_power::ThousandCutsPower,
    PowerId::TimeWarp => time_warp_power::TimeWarpPower,
    PowerId::ToolsOfTheTrade => tools_of_the_trade_power::ToolsOfTheTradePower,
    PowerId::Unawakened => unawakened_power::UnawakenedPower,
    PowerId::Vigor => vigor_power::VigorPower,
    PowerId::Vulnerable => vulnerable_power::VulnerablePower,
    PowerId::WaveOfTheHandPower => wave_of_the_hand_power::WaveOfTheHandPower,
    PowerId::Weakened => weak_power::WeakPower,
    PowerId::WireheadingPower => foresight_power::ForesightPower,
    PowerId::WraithFormV2 => wraith_form_power::WraithFormPower,
    PowerId::WrathNextTurnPower => wrath_next_turn_power::WrathNextTurnPower,
}

/// The constructor a power class offers to core code ([`PowerClass::ctor`]), by id.
pub fn ctor(id: PowerId) -> Option<PowerCtor> {
    power_dispatch!(id => ctor())
}

// ---------------------------------------------------------------------------------------------
// Hook dispatchers: each calls the hook of the power's class.

/// `atDamageGive(damage, type, card)` → `atDamageGive(damage, type)`.
#[inline(always)]
pub fn at_damage_give(
    g: &Game,
    p: PowerRef,
    damage: f32,
    ty: DamageType,
    _card: Option<CardRef>,
) -> f32 {
    power_dispatch!(g.powers[p].id => at_damage_give(g, p, damage, ty))
}

/// `atDamageReceive(damage, type, card)` → `atDamageReceive(damage, type)`.
pub fn at_damage_receive(
    g: &Game,
    p: PowerRef,
    damage: f32,
    ty: DamageType,
    _card: Option<CardRef>,
) -> f32 {
    power_dispatch!(g.powers[p].id => at_damage_receive(g, p, damage, ty))
}

/// `atDamageFinalGive(damage, type, card)`.
pub fn at_damage_final_give(
    g: &Game,
    p: PowerRef,
    damage: f32,
    ty: DamageType,
    _card: Option<CardRef>,
) -> f32 {
    power_dispatch!(g.powers[p].id => at_damage_final_give(g, p, damage, ty))
}

/// `atDamageFinalReceive(damage, type, card)`.
pub fn at_damage_final_receive(
    g: &Game,
    p: PowerRef,
    damage: f32,
    ty: DamageType,
    _card: Option<CardRef>,
) -> f32 {
    power_dispatch!(g.powers[p].id => at_damage_final_receive(g, p, damage, ty))
}

/// `modifyBlock(blockAmount, card)` → `modifyBlock(blockAmount)`.
pub fn modify_block(g: &Game, p: PowerRef, block: f32, card: CardRef) -> f32 {
    power_dispatch!(g.powers[p].id => modify_block(g, p, block, card))
}

/// `modifyBlockLast(blockAmount)`.
pub fn modify_block_last(g: &Game, p: PowerRef, block: f32) -> f32 {
    power_dispatch!(g.powers[p].id => modify_block_last(g, p, block))
}

/// `onGainedBlock(float)`.
pub fn on_gained_block(g: &mut Game, p: PowerRef, block: f32) {
    power_dispatch!(g.powers[p].id => on_gained_block(g, p, block))
}

/// `onPlayerGainedBlock(float)`.
pub fn on_player_gained_block(g: &mut Game, p: PowerRef, block: f32) -> i32 {
    power_dispatch!(g.powers[p].id => on_player_gained_block(g, p, block))
}

/// `onHeal(healAmount)`.
pub fn on_heal(g: &mut Game, p: PowerRef, heal: i32) -> i32 {
    power_dispatch!(g.powers[p].id => on_heal(g, p, heal))
}

/// `onAttackToChangeDamage(info, damageAmount)`.
pub fn on_attack_to_change_damage(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32) -> i32 {
    power_dispatch!(g.powers[p].id => on_attack_to_change_damage(g, p, info, d))
}

/// `onAttackedToChangeDamage(info, damageAmount)`.
pub fn on_attacked_to_change_damage(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32) -> i32 {
    power_dispatch!(g.powers[p].id => on_attacked_to_change_damage(g, p, info, d))
}

/// `onAttack(info, damageAmount, target)`.
pub fn on_attack(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32, target: Creature) {
    power_dispatch!(g.powers[p].id => on_attack(g, p, info, d, target))
}

/// `wasHPLost(info, damageAmount)`.
pub fn was_hp_lost(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32) {
    power_dispatch!(g.powers[p].id => was_hp_lost(g, p, info, d))
}

/// `onAttacked(info, damageAmount)`.
pub fn on_attacked(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32) -> i32 {
    power_dispatch!(g.powers[p].id => on_attacked(g, p, info, d))
}

/// `onLoseHp(damageAmount)`.
pub fn on_lose_hp(g: &mut Game, p: PowerRef, d: i32) -> i32 {
    power_dispatch!(g.powers[p].id => on_lose_hp(g, p, d))
}

/// `onInflictDamage(info, damageAmount, target)`.
pub fn on_inflict_damage(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32, target: Creature) {
    power_dispatch!(g.powers[p].id => on_inflict_damage(g, p, info, d, target))
}

/// `onDeath()`.
pub fn on_death(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => on_death(g, p))
}

/// `atStartOfTurn()`.
pub fn at_start_of_turn(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => at_start_of_turn(g, p))
}

/// `duringTurn()`.
pub fn during_turn(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => during_turn(g, p))
}

/// `atStartOfTurnPostDraw()`.
pub fn at_start_of_turn_post_draw(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => at_start_of_turn_post_draw(g, p))
}

/// `atEndOfTurn(isPlayer)`.
pub fn at_end_of_turn(g: &mut Game, p: PowerRef, is_player: bool) {
    power_dispatch!(g.powers[p].id => at_end_of_turn(g, p, is_player))
}

/// `atEndOfTurnPreEndTurnCards(isPlayer)`.
pub fn at_end_of_turn_pre_end_turn_cards(g: &mut Game, p: PowerRef, is_player: bool) {
    power_dispatch!(g.powers[p].id => at_end_of_turn_pre_end_turn_cards(g, p, is_player))
}

/// `atEndOfRound()`.
pub fn at_end_of_round(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => at_end_of_round(g, p))
}

/// `onScry()`.
pub fn on_scry(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => on_scry(g, p))
}

/// `triggerMarks(card)`.
pub fn trigger_marks(g: &mut Game, p: PowerRef, card: CardRef) {
    power_dispatch!(g.powers[p].id => trigger_marks(g, p, card))
}

/// `onChangeStance(oldStance, newStance)`.
pub fn on_change_stance(g: &mut Game, p: PowerRef, old_stance: StanceId, new_stance: StanceId) {
    power_dispatch!(g.powers[p].id => on_change_stance(g, p, old_stance, new_stance))
}

/// `onPlayCard(card, m)`.
pub fn on_play_card(g: &mut Game, p: PowerRef, card: CardRef, m: Option<MonRef>) {
    power_dispatch!(g.powers[p].id => on_play_card(g, p, card, m))
}

/// `onUseCard(card, action)`.
pub fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, action: &mut UseCardAction) {
    power_dispatch!(g.powers[p].id => on_use_card(g, p, card, action))
}

/// `onAfterUseCard(card, action)`.
pub fn on_after_use_card(g: &mut Game, p: PowerRef, card: CardRef, action: &mut UseCardAction) {
    power_dispatch!(g.powers[p].id => on_after_use_card(g, p, card, action))
}

/// `onAfterCardPlayed(usedCard)`.
pub fn on_after_card_played(g: &mut Game, p: PowerRef, card: CardRef) {
    power_dispatch!(g.powers[p].id => on_after_card_played(g, p, card))
}

/// `onCardDraw(card)`.
pub fn on_card_draw(g: &mut Game, p: PowerRef, card: CardRef) {
    power_dispatch!(g.powers[p].id => on_card_draw(g, p, card))
}

/// `onDrawOrDiscard()`.
pub fn on_draw_or_discard(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => on_draw_or_discard(g, p))
}

/// `onEnergyRecharge()`.
pub fn on_energy_recharge(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => on_energy_recharge(g, p))
}

/// `onApplyPower(power, target, source)`.
pub fn on_apply_power(
    g: &mut Game,
    p: PowerRef,
    power: PowerRef,
    target: Creature,
    source: Creature,
) {
    power_dispatch!(g.powers[p].id => on_apply_power(g, p, power, target, source))
}

/// `onVictory()`.
pub fn on_victory(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => on_victory(g, p))
}

/// `onExhaust(card)`.
pub fn on_exhaust(g: &mut Game, p: PowerRef, card: CardRef) {
    power_dispatch!(g.powers[p].id => on_exhaust(g, p, card))
}

/// `canPlayCard(card)`.
pub fn can_play_card(g: &Game, p: PowerRef, card: CardRef) -> bool {
    power_dispatch!(g.powers[p].id => can_play_card(g, p, card))
}

/// `onRemove()`. No ported class overrides it in Java; Weak, Frail and Vulnerable implement it
/// only to count coverage (`weak_power`).
pub fn on_remove(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => on_remove(g, p))
}

/// `onSpecificTrigger()`.
pub fn on_specific_trigger(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => on_specific_trigger(g, p))
}

/// `onInitialApplication()`.
pub fn on_initial_application(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => on_initial_application(g, p))
}

/// `stackPower(stackAmount)`.
pub fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
    power_dispatch!(g.powers[p].id => stack_power(g, p, amount))
}

/// `reducePower(reduceAmount)`.
pub fn reduce_power(g: &mut Game, p: PowerRef, amount: i32) {
    power_dispatch!(g.powers[p].id => reduce_power(g, p, amount))
}

/// `updateDescription()`.
pub fn update_description(g: &mut Game, p: PowerRef) {
    power_dispatch!(g.powers[p].id => update_description(g, p))
}
