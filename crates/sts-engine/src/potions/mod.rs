//! Java: com/megacrit/cardcrawl/potions/AbstractPotion.java — the potion object, the class trait
//! ([`PotionClass`]: one method per overridable method a ported call site reaches, whose default
//! is the base body) and one dispatcher per hook, with `PotionHelper.getPotion` ([`new`]) and
//! `getPotency()` ([`get_potency`]).
//!
//! **Adding a class** is its file (`impl PotionClass for …`), its `pub mod` line and its line in
//! [`potion_classes!`]'s list below; the list derives everything else (the [`PotionData`]
//! variant, [`is_implemented`], every dispatcher's arm, the declared fields).
//!
//! A potion is addressed by its slot: its index in `player.potions`, which is Java's `slot` field
//! (`setAsObtained(slot)`, J:potions/AbstractPotion.java:564-568; an empty `PotionSlot` is
//! `None`). A class's constant data (rarity, `targetRequired`, `isThrown`, the A0 potency) is the
//! jar dump (`PotionDef`).
//!
//! **`potency`** (:62, set by `initializeData`: `this.potency = this.getPotency()`) is derived,
//! not stored: [`get_potency`] is `getPotency()`. The field and the derivation agree whenever a
//! use reads it: a potion is built after the relics (the SetupOp's step 4, protocol.md §4.5),
//! Sacred Bark's `onEquip` runs `initializeData` again over the held potions
//! (J:relics/SacredBark.java:19-23), and no relic leaves the player. Gambler's Brew's
//! `initializeData` leaves the field at 0, its `getPotency` too. Entropic Brew's constructor sets
//! it to `getPotency()`, `player.potionSlots` (doubled under Sacred Bark), which nothing changes
//! in combat (`PotionClass::get_potency_of`; its `use` reads the slot count itself). The
//! canonical potion record is its id alone (canonical_state.md §8), and no class declares a
//! private field (`java_fields!`): a class that does needs an `f` in both dumps first.

pub mod ambrosia;
pub mod ancient_potion;
pub mod attack_potion;
pub mod blessing_of_the_forge;
pub mod block_potion;
pub mod blood_potion;
pub mod bottled_miracle;
pub mod colorless_potion;
pub mod cultist_potion;
pub mod cunning_potion;
pub mod dexterity_potion;
pub mod distilled_chaos_potion;
pub mod duplication_potion;
pub mod elixir;
pub mod energy_potion;
pub mod entropic_brew;
pub mod essence_of_darkness;
pub mod essence_of_steel;
pub mod explosive_potion;
pub mod fairy_potion;
pub mod fear_potion;
pub mod fire_potion;
pub mod focus_potion;
pub mod fruit_juice;
pub mod gamblers_brew;
pub mod ghost_in_a_jar;
pub mod heart_of_iron;
pub mod liquid_bronze;
pub mod liquid_memories;
pub mod poison_potion;
pub mod potion_of_capacity;
pub mod power_potion;
pub mod regen_potion;
pub mod skill_potion;
pub mod smoke_bomb;
pub mod snecko_oil;
pub mod speed_potion;
pub mod stance_potion;
pub mod steroid_potion;
pub mod strength_potion;
pub mod swift_potion;
pub mod weaken_potion;

use crate::canonical::fields::{ClassInfo, JavaFields, NoFields};
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::{PotionId, RelicId};
use crate::monsters::monster_group;
use crate::rooms::RoomClass;

/// The logic fields of one `AbstractPotion` object: its class (`ID`) and the class's private
/// fields. Its `slot` is its index in `player.potions`; `potency` is [`get_potency`].
#[derive(Clone, Debug, PartialEq)]
pub struct Potion {
    pub id: PotionId,
    /// The class's private fields.
    pub data: PotionData,
}

/// `PotionHelper.getPotion(id)` (J:helpers/PotionHelper.java:165-243): `new X()`, whose
/// constructor ends in `initializeData()` (text and `potency`, see the module docs).
pub fn new(id: PotionId) -> Potion {
    let data = new_data(id);
    debug_assert!(
        data_matches(id, &data),
        "{id:?}: a class with fields must override `PotionClass::new_data` (got {data:?})"
    );
    Potion { id, data }
}

/// The potion's `potency` field (the module docs: [`get_potency`] of its class).
pub fn potency(g: &Game, slot: usize) -> i32 {
    get_potency(g, id_at(g, slot))
}

/// The class of the potion in slot `slot` (panics on an empty `PotionSlot`: Java never calls a
/// potion method there).
pub fn id_at(g: &Game, slot: usize) -> PotionId {
    g.player.potions[slot]
        .as_ref()
        .expect("a potion in the slot (an empty PotionSlot has no hooks)")
        .id
}

/// `getCurrRoom().event != null && getCurrRoom().event instanceof WeMeetAgain`: the room's event
/// is We Meet Again (its potion offer must stay, so no potion is drunk or discarded there).
fn in_we_meet_again(g: &Game) -> bool {
    g.room
        .event
        .as_ref()
        .is_some_and(|e| e.id == crate::generated::ids::EventId::WeMeetAgain)
}

/// `canUse()` (J:potions/AbstractPotion.java:386-393), the base body: false in the We Meet
/// Again event, else a monster group that is not basically dead, the turn not ended and the
/// room in COMBAT.
pub fn base_can_use(g: &Game) -> bool {
    // `monsters != null`: every room but the one before the first transition (`is_battle_ending`).
    !in_we_meet_again(g)
        && g.room.class != RoomClass::None
        && !monster_group::are_monsters_basically_dead(g)
        && !g.am.turn_has_ended
        && g.room.phase == RoomPhase::Combat
}

/// The `canUse()` of the potions usable outside combat (Blood Potion, Fruit Juice, Entropic
/// Brew): false once the turn has ended in combat, else true outside the We Meet Again event
/// (J:potions/BloodPotion.java:41-45 and the same body in FruitJuice.java:34-38 and
/// EntropicBrew.java:51-55).
pub fn can_use_out_of_combat_too(g: &Game) -> bool {
    if g.am.turn_has_ended && g.room.phase == RoomPhase::Combat {
        return false;
    }
    !in_we_meet_again(g)
}

/// Implemented by [`potion_classes!`] for the classes of its list, so a class file without its
/// line there does not compile.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not in the list of `potion_classes!`",
    label = "add `PotionId::… => module::{Self}` to the list in potions/mod.rs",
    note = "registering a class is its `pub mod` line and its line in the family's list"
)]
pub trait Registered {}

/// One potion class: `AbstractPotion`'s overridable methods that have a ported call site
/// (argument `slot` is the potion's index in `player.potions`). Each default is the base body
/// (J:potions/AbstractPotion.java); a class overrides what its Java class overrides. Private
/// helpers are free functions of the class's module.
pub trait PotionClass: Registered {
    /// Content registration: whether the class and everything it creates (powers, cards,
    /// actions) is ported. Specs and masks refuse content whose class is not.
    const PORTED: bool;
    /// The class's private instance fields ([`java_fields!`](crate::java_fields)), or
    /// [`NoFields`].
    type Fields: JavaFields;

    /// The private fields of a new potion object (the constructor's field initialisers): a class
    /// with fields must return its [`PotionData`] variant ([`new`] checks it in debug builds).
    fn new_data() -> PotionData {
        PotionData::None
    }

    /// `use(target)`: abstract (:377); every class overrides it.
    fn use_(g: &mut Game, slot: usize, target: Option<Creature>);

    /// `canUse()` (:386-393).
    fn can_use(g: &Game, _slot: usize) -> bool {
        base_can_use(g)
    }

    /// `canDiscard()` (:379-381): false while the current room's event is We Meet Again (its
    /// potion offer must stay).
    fn can_discard(g: &Game, _slot: usize) -> bool {
        !in_we_meet_again(g)
    }

    /// `getPotency(int ascensionLevel)` (:676, abstract; [`get_potency`] applies Sacred Bark):
    /// `a0` is the jar's `getPotency(0)` (`PotionDef::potency`), which every in-scope override
    /// but Entropic Brew's returns at any level.
    fn get_potency_of(_g: &Game, a0: i32) -> i32 {
        a0
    }
}

/// `AbstractPotion` itself: the base bodies, for a potion whose class is not in the list.
pub struct Base;

impl Registered for Base {}

impl PotionClass for Base {
    const PORTED: bool = false;
    type Fields = NoFields;

    fn use_(g: &mut Game, _slot: usize, _target: Option<Creature>) {
        crate::content_missing(g, "AbstractPotion.use: a potion class outside the list");
    }
}

/// The list of potion classes. From each line `PotionId::X => module::Class` it derives: a
/// compile-time check that `module::ID` is `PotionId::X`; [`Registered`] for the class; the
/// [`PotionData`] variant `X` holding the class's fields, and the class's accessors
/// `Class::f(g, slot)` and `Class::f_mut(g, slot)`; the class's row in [`CLASSES`] (so its declared
/// fields are in `canonical_fields.json`) and its arms in [`is_implemented`] and, through
/// `potion_dispatch!`, in every dispatcher below.
macro_rules! potion_classes {
    ($( PotionId::$id:ident => $m:ident :: $t:ident ),* $(,)?) => {
        potion_classes! { @emit ($) $( $id [$m::$t] ($m) )* }
    };
    (@emit ($d:tt) $( $id:ident [$t:ty] ($($seg:ident)::+) )*) => {
        $( const _: () = assert!(
            matches!($($seg)::+::ID, PotionId::$id),
            concat!("the class list pairs ", stringify!($id), " with a module whose ID differs")
        ); )*
        $( impl Registered for $t {} )*

        /// The private fields of a potion object: the variant of its class, or `None` for a class
        /// without fields ([`PotionClass::new_data`]).
        #[derive(Clone, Debug, PartialEq)]
        pub enum PotionData {
            None,
            $( $id(<$t as PotionClass>::Fields), )*
        }

        $(
            impl $t {
                /// This class's fields of the potion in `player.potions[slot]`.
                #[allow(dead_code)]
                pub fn f(g: &Game, slot: usize) -> &<$t as PotionClass>::Fields {
                    match g.player.potions[slot].as_ref().map(|p| &p.data) {
                        Some(PotionData::$id(f)) => f,
                        other => unreachable!(
                            concat!(stringify!($id), " potion without its fields: {:?}"),
                            other
                        ),
                    }
                }

                /// This class's fields of the potion in `player.potions[slot]`, to write.
                #[allow(dead_code)]
                pub fn f_mut(g: &mut Game, slot: usize) -> &mut <$t as PotionClass>::Fields {
                    match g.player.potions[slot].as_mut().map(|p| &mut p.data) {
                        Some(PotionData::$id(f)) => f,
                        other => unreachable!(
                            concat!(stringify!($id), " potion without its fields: {:?}"),
                            other
                        ),
                    }
                }
            }
        )*

        /// Every class of the list, in list order.
        pub const CLASSES: &[ClassInfo<PotionId>] = &[
            $( ClassInfo {
                id: PotionId::$id,
                ported: <$t as PotionClass>::PORTED,
                fields: <<$t as PotionClass>::Fields as JavaFields>::DECLS,
            }, )*
        ];

        /// Whether the engine implements a potion class (content gate for specs): its
        /// [`PotionClass::PORTED`].
        pub fn is_implemented(id: PotionId) -> bool {
            match id {
                $( PotionId::$id => <$t as PotionClass>::PORTED, )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// The declared private fields of a potion class (none for a class outside the list).
        pub fn declared_fields(id: PotionId) -> &'static [crate::canonical::fields::FieldDecl] {
            match id {
                $( PotionId::$id => <<$t as PotionClass>::Fields as JavaFields>::DECLS, )*
                #[allow(unreachable_patterns)]
                _ => &[],
            }
        }

        /// Changes every private field ([`JavaFields::perturb`]; for the env's
        /// non-interference tests).
        pub fn perturb_f(d: &mut PotionData) {
            match d {
                PotionData::None => {}
                $( PotionData::$id(f) => f.perturb(), )*
            }
        }

        /// Whether `d` is a value a potion of class `id` may hold: `None` for a class without
        /// fields (or outside the list), its own variant otherwise.
        pub fn data_matches(id: PotionId, d: &PotionData) -> bool {
            match d {
                PotionData::None => declared_fields(id).is_empty(),
                $( PotionData::$id(_) => id == PotionId::$id, )*
            }
        }

        /// `potion_dispatch!(id => hook(args…))`: calls `hook` of the class of `id` (the base
        /// bodies for an id outside the list).
        macro_rules! potion_dispatch {
            ($d idv:expr => $d hook:ident ( $d ( $d a:expr ),* )) => {
                match $d idv {
                    $( PotionId::$id => <$t as PotionClass>::$d hook( $d ( $d a ),* ), )*
                    #[allow(unreachable_patterns)]
                    _ => <Base as PotionClass>::$d hook( $d ( $d a ),* ),
                }
            };
        }
    };
}

potion_classes! {
    PotionId::Ambrosia => ambrosia::Ambrosia,
    PotionId::AncientPotion => ancient_potion::AncientPotion,
    PotionId::AttackPotion => attack_potion::AttackPotion,
    PotionId::BlessingOfTheForge => blessing_of_the_forge::BlessingOfTheForge,
    PotionId::BlockPotion => block_potion::BlockPotion,
    PotionId::BloodPotion => blood_potion::BloodPotion,
    PotionId::BottledMiracle => bottled_miracle::BottledMiracle,
    PotionId::ColorlessPotion => colorless_potion::ColorlessPotion,
    PotionId::CultistPotion => cultist_potion::CultistPotion,
    PotionId::CunningPotion => cunning_potion::CunningPotion,
    PotionId::DexterityPotion => dexterity_potion::DexterityPotion,
    PotionId::DistilledChaos => distilled_chaos_potion::DistilledChaosPotion,
    PotionId::DuplicationPotion => duplication_potion::DuplicationPotion,
    PotionId::ElixirPotion => elixir::Elixir,
    PotionId::EnergyPotion => energy_potion::EnergyPotion,
    PotionId::EntropicBrew => entropic_brew::EntropicBrew,
    PotionId::EssenceOfDarkness => essence_of_darkness::EssenceOfDarkness,
    PotionId::EssenceOfSteel => essence_of_steel::EssenceOfSteel,
    PotionId::ExplosivePotion => explosive_potion::ExplosivePotion,
    PotionId::FairyPotion => fairy_potion::FairyPotion,
    PotionId::FearPotion => fear_potion::FearPotion,
    PotionId::FirePotion => fire_potion::FirePotion,
    PotionId::FocusPotion => focus_potion::FocusPotion,
    PotionId::FruitJuice => fruit_juice::FruitJuice,
    PotionId::GamblersBrew => gamblers_brew::GamblersBrew,
    PotionId::GhostInAJar => ghost_in_a_jar::GhostInAJar,
    PotionId::HeartOfIron => heart_of_iron::HeartOfIron,
    PotionId::LiquidBronze => liquid_bronze::LiquidBronze,
    PotionId::LiquidMemories => liquid_memories::LiquidMemories,
    PotionId::PoisonPotion => poison_potion::PoisonPotion,
    PotionId::PotionOfCapacity => potion_of_capacity::PotionOfCapacity,
    PotionId::PowerPotion => power_potion::PowerPotion,
    PotionId::RegenPotion => regen_potion::RegenPotion,
    PotionId::SkillPotion => skill_potion::SkillPotion,
    PotionId::SmokeBomb => smoke_bomb::SmokeBomb,
    PotionId::SneckoOil => snecko_oil::SneckoOil,
    PotionId::SpeedPotion => speed_potion::SpeedPotion,
    PotionId::StancePotion => stance_potion::StancePotion,
    PotionId::SteroidPotion => steroid_potion::SteroidPotion,
    PotionId::StrengthPotion => strength_potion::StrengthPotion,
    PotionId::SwiftPotion => swift_potion::SwiftPotion,
    PotionId::WeakPotion => weaken_potion::WeakenPotion,
}

/// The private fields of a new potion object of class `id` ([`PotionClass::new_data`]).
pub fn new_data(id: PotionId) -> PotionData {
    potion_dispatch!(id => new_data())
}

// ---------------------------------------------------------------------------------------------
// Hook dispatchers (argument `slot` is the potion's index in `player.potions`): each calls the
// hook of the potion's class.

/// `use(target)`.
pub fn use_(g: &mut Game, slot: usize, target: Option<Creature>) {
    g.tally.potions_used += 1; // not Java: game::Tally
    // Not Java: the potion's content gate. A class that is not `PORTED` stops the episode
    // `Unimplemented` with its id and its body (a stub's `todo!`) is not run, as a potion id
    // without a class did before the multi-character stub pass (`Base::use_`). A run of another
    // class holds its own potions from Neow's THREE_SMALL_POTIONS on (J:neow/NeowReward.java:
    // 278-282); every potion an Ironclad can hold is ported.
    let id = id_at(g, slot);
    if !is_implemented(id) {
        crate::content_missing(g, id.java_id());
        return;
    }
    potion_dispatch!(id_at(g, slot) => use_(g, slot, target))
}

/// `canUse()`.
pub fn can_use(g: &Game, slot: usize) -> bool {
    potion_dispatch!(id_at(g, slot) => can_use(g, slot))
}

/// `canDiscard()`.
pub fn can_discard(g: &Game, slot: usize) -> bool {
    potion_dispatch!(id_at(g, slot) => can_discard(g, slot))
}

/// `getPotency()` (J:potions/AbstractPotion.java:678-685): `getPotency(ascensionLevel)` (the
/// class hook [`PotionClass::get_potency_of`]), doubled while the player holds Sacred Bark. No
/// in-scope class's `getPotency(int)` reads its argument, and all but Entropic Brew's (the slot
/// count) return a constant, so the hook's default is the jar's `getPotency(0)`,
/// `PotionDef::potency`.
pub fn get_potency(g: &Game, id: PotionId) -> i32 {
    let mut potency = potion_dispatch!(id => get_potency_of(g, id.def().potency));
    // `AbstractDungeon.player != null`: always, in the engine.
    if abstract_player::has_relic(g, RelicId::SacredBark) {
        potency *= 2;
    }
    potency
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The canonical potion record is `{"id"}` alone (canonical_state.md §8): no class may
    /// declare a private field until both dumps write an `f` for potions.
    #[test]
    fn no_potion_class_declares_fields() {
        for c in CLASSES {
            assert!(c.fields.is_empty(), "{:?} declares fields", c.id);
        }
    }

    /// `getPotency()` doubles the A0 potency while Sacred Bark is held.
    #[test]
    fn potency_doubles_with_sacred_bark() {
        let mut g = Game::new(1);
        assert_eq!(get_potency(&g, PotionId::BlockPotion), 12);
        assert_eq!(get_potency(&g, PotionId::FairyPotion), 30);
        g.player
            .relics
            .push(crate::relics::Relic::make_copy(RelicId::SacredBark));
        assert_eq!(get_potency(&g, PotionId::BlockPotion), 24);
        assert_eq!(get_potency(&g, PotionId::FairyPotion), 60);
    }

    /// Entropic Brew's `getPotency(int)` is `player.potionSlots` (J:potions/EntropicBrew.java:
    /// 58-60), not the jar dump's 3; Sacred Bark doubles it too.
    #[test]
    fn entropic_brew_potency_is_the_slot_count() {
        let mut g = Game::new(1);
        assert_eq!(PotionId::EntropicBrew.def().potency, 3);
        g.player.potion_slots = 2;
        assert_eq!(get_potency(&g, PotionId::EntropicBrew), 2);
        g.player.potion_slots = 5;
        assert_eq!(get_potency(&g, PotionId::EntropicBrew), 5);
        g.player
            .relics
            .push(crate::relics::Relic::make_copy(RelicId::SacredBark));
        assert_eq!(get_potency(&g, PotionId::EntropicBrew), 10);
    }
}
