//! Java: com/megacrit/cardcrawl/rooms/ — the current room's state and behaviour.

pub mod abstract_room;
pub mod campfire_ui;
pub mod empty_room;
pub mod event_room;
pub mod monster_room;
pub mod monster_room_boss;
pub mod monster_room_elite;
pub mod neow_room;
pub mod rest_room;
pub mod shop_room;
pub mod treasure_room;
pub mod treasure_room_boss;
pub mod true_victory_room;
pub mod victory_room;

use crate::events::EventState;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::rewards::chests::Chest;
use crate::rewards::reward_item::RewardItem;
use campfire_ui::CampfireUi;
use shop_room::Shop;

/// The room's class (canonical `room.class`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomClass {
    /// Before the first room of an episode (the oracle's Neow room is out of scope in M0).
    None,
    MonsterRoom,
    /// `MonsterRoomElite extends MonsterRoom`.
    MonsterRoomElite,
    /// `MonsterRoomBoss extends MonsterRoom`.
    MonsterRoomBoss,
    /// `rooms.EventRoom` (J:rooms/EventRoom.java): a `?` node's room until `nextRoomTransition`
    /// rolls what it becomes (M3 track B/D).
    EventRoom,
    /// `neow.NeowRoom` (J:neow/NeowRoom.java): the run's first room, at `currMapNode (0, -1)`.
    NeowRoom,
    /// `rooms.TreasureRoom` (J:rooms/TreasureRoom.java): row 8's chest (M3 track B).
    TreasureRoom,
    /// `rooms.TreasureRoomBoss` (J:rooms/TreasureRoomBoss.java): the boss chest (M3 track B).
    TreasureRoomBoss,
    /// `rooms.RestRoom` (J:rooms/RestRoom.java): the campfire (M3 track B).
    RestRoom,
    /// `rooms.ShopRoom` (J:rooms/ShopRoom.java): the merchant (M3 track S).
    ShopRoom,
    /// `rooms.EmptyRoom` (J:rooms/EmptyRoom.java) as a room object of its own (Exordium's
    /// `currMapNode.room` when the NEOW_SKIP tip is unset: never under the pinned profile).
    /// [`RoomClass::None`] is the engine's pre-episode room with the same Java class name.
    EmptyRoom,
    /// `rooms.VictoryRoom` (J:rooms/VictoryRoom.java): the run's end after the Act-3 boss (M5),
    /// `rooms::victory_room`; with the final act and the three keys, SpireHeart's door to Act 4.
    VictoryRoom,
    /// `rooms.TrueVictoryRoom` (J:rooms/TrueVictoryRoom.java): the run's end after the Heart
    /// (Act 4, behind the final act), `rooms::true_victory_room`; also TheEnding's map node
    /// `(3, 4)`, never entered from the map.
    TrueVictoryRoom,
}

impl RoomClass {
    pub const fn java_class(self) -> &'static str {
        match self {
            RoomClass::None => "rooms.EmptyRoom",
            RoomClass::MonsterRoom => "rooms.MonsterRoom",
            RoomClass::MonsterRoomElite => "rooms.MonsterRoomElite",
            RoomClass::MonsterRoomBoss => "rooms.MonsterRoomBoss",
            RoomClass::EventRoom => "rooms.EventRoom",
            RoomClass::NeowRoom => "neow.NeowRoom",
            RoomClass::TreasureRoom => "rooms.TreasureRoom",
            RoomClass::TreasureRoomBoss => "rooms.TreasureRoomBoss",
            RoomClass::RestRoom => "rooms.RestRoom",
            RoomClass::ShopRoom => "rooms.ShopRoom",
            RoomClass::EmptyRoom => "rooms.EmptyRoom",
            RoomClass::VictoryRoom => "rooms.VictoryRoom",
            RoomClass::TrueVictoryRoom => "rooms.TrueVictoryRoom",
        }
    }

    /// Java's `instanceof MonsterRoom`: the three combat room classes.
    pub const fn is_monster_room(self) -> bool {
        matches!(
            self,
            RoomClass::MonsterRoom | RoomClass::MonsterRoomElite | RoomClass::MonsterRoomBoss
        )
    }

    /// `getMapSymbol()` of a fresh room of this class (`mapSymbol` set in the constructors:
    /// J:rooms/MonsterRoom.java:17, MonsterRoomElite.java:20, MonsterRoomBoss.java:13,
    /// EventRoom.java:12, TreasureRoom.java:23, RestRoom.java:17, ShopRoom.java:23;
    /// `AbstractRoom.mapSymbol` stays `null` for the rest). The map's legend and the jar golden's
    /// node codes use it.
    pub const fn map_symbol(self) -> Option<&'static str> {
        match self {
            RoomClass::MonsterRoom => Some("M"),
            RoomClass::MonsterRoomElite => Some("E"),
            RoomClass::MonsterRoomBoss => Some("B"),
            RoomClass::EventRoom => Some("?"),
            RoomClass::TreasureRoom => Some("T"),
            RoomClass::RestRoom => Some("R"),
            RoomClass::ShopRoom => Some("$"),
            RoomClass::None
            | RoomClass::NeowRoom
            | RoomClass::TreasureRoomBoss
            | RoomClass::EmptyRoom
            | RoomClass::VictoryRoom
            | RoomClass::TrueVictoryRoom => None,
        }
    }
}

/// The `AbstractRoom` fields game logic reads (J:rooms/AbstractRoom.java:64-92), plus the
/// subclasses' own (`TreasureRoom.chest`, `RestRoom.campfireUI`, `TreasureRoomBoss.choseRelic`).
#[derive(Debug, PartialEq)]
pub struct Room {
    pub class: RoomClass,
    pub phase: RoomPhase,
    pub is_battle_over: bool,
    pub cannot_lose: bool,
    /// `eliteTrigger` (:79): true in a `MonsterRoomElite` (its constructor), never in a
    /// `MonsterRoomBoss`; the events that set it on their own room are M3. Read by Sling,
    /// Preserved Insect and Slaver's Collar. Not dumped: canonical `room` format 1 has no such
    /// field, and in a combat scenario it follows from `room.class`.
    pub elite_trigger: bool,
    pub skip_monster_turn: bool,
    pub smoked: bool,
    pub mugged: bool,
    /// `combatEvent` (:84): a `?` node that rolled a MONSTER or ELITE room (J:dungeons/
    /// AbstractDungeon.java:1894-1896).
    pub combat_event: bool,
    /// `phase == COMBAT && AbstractRoom.waitTimer > 0`: the combat-start gate (R-GATE).
    pub combat_start_pending: bool,
    /// `rewardTime` (:86): set by the reward screens' `open`/`reopen`, read by
    /// `closeCurrentScreen`'s tail (DESIGN §4.10). False in every M1 room; not dumped yet
    /// (canonical `room` format 1 has no such field; rewards are M3).
    pub reward_time: bool,
    /// `rewardAllowed` (:85): whether the end-battle block opens the reward screen. Events clear
    /// it on their own room (track D); every combat room keeps `true`.
    pub reward_allowed: bool,
    /// `rewards` (:66): the room's reward items in order, as the end-battle block
    /// (`addGoldToRewards`, `dropReward`, `addPotionToRewards`), a thief's death
    /// (`addStolenGoldToRewards`) and the chests and events build them. The combat reward screen
    /// copies them at `setupItemReward` and adds the card reward there. Not in canonical format 1
    /// (format 2, track F).
    pub rewards: Vec<RewardItem>,
    /// `relics` (:65): the relics spawned into the room by `spawnRelicAndObtain`, as indices into
    /// `player.relics` (Java holds the same objects in both lists). `updateObjects` runs their
    /// fly-in and drops the done ones; Q waits for it to be empty (DESIGN §4.9). Invariant: a relic
    /// in this list is not removed from `player.relics` while it flies (no in-scope code does).
    pub relics: Vec<usize>,
    /// `baseRareCardChance` and `baseUncommonCardChance` (:87-88): 3 and 37 in `AbstractRoom`,
    /// 10 and 40 in `MonsterRoomElite` (J:rooms/MonsterRoomElite.java:24-25). `rareCardChance` and
    /// `uncommonCardChance` (:89-90) are recomputed from these at every `getCardRarity` (:133-134)
    /// and read nowhere else: locals there.
    pub base_rare_card_chance: i32,
    pub base_uncommon_card_chance: i32,
    /// `TreasureRoom.chest` / `TreasureRoomBoss.chest` (J:rooms/TreasureRoom.java:17,
    /// TreasureRoomBoss.java:18): `None` until `onPlayerEntry`, and in every other class.
    pub chest: Option<Chest>,
    /// `RestRoom.campfireUI` (J:rooms/RestRoom.java:13): `None` until `onPlayerEntry`, and in
    /// every other class.
    pub campfire: Option<CampfireUi>,
    /// `TreasureRoomBoss.choseRelic` (J:rooms/TreasureRoomBoss.java:21).
    pub chose_relic: bool,
    /// `event` (:69): an `EventRoom`'s or `NeowRoom`'s event object, its dialog and its class's
    /// fields (`crate::events`); `None` in every other class (a `?` room rolled into a combat has
    /// none). Dumped as `room.event` (canonical format 2).
    pub event: Option<Box<EventState>>,
    /// `ShopRoom`'s own state (J:rooms/ShopRoom.java:17-18: `shopRarityBonus`, `merchant`):
    /// `Some` in a `ShopRoom` from its constructor on, `None` in every other class. The stock is
    /// the shop screen's (`Ui::shop_screen`).
    pub shop: Option<Shop>,
}

crate::clone_fields!(Room {
    class,
    phase,
    is_battle_over,
    cannot_lose,
    elite_trigger,
    skip_monster_turn,
    smoked,
    mugged,
    combat_event,
    combat_start_pending,
    reward_time,
    reward_allowed,
    rewards,
    relics,
    base_rare_card_chance,
    base_uncommon_card_chance,
    chest,
    campfire,
    chose_relic,
    event,
    shop,
});

impl Room {
    pub fn none() -> Room {
        Room {
            class: RoomClass::None,
            phase: RoomPhase::Incomplete,
            is_battle_over: false,
            cannot_lose: false,
            elite_trigger: false,
            skip_monster_turn: false,
            smoked: false,
            mugged: false,
            combat_event: false,
            combat_start_pending: false,
            reward_time: false,
            reward_allowed: true,
            // Capacity up front (DESIGN §11): a thief's death adds the STOLEN_GOLD item during
            // combat, on the decision path, which may not allocate. Six items is the most a room
            // builds (gold, two relics, a potion, two card rewards) and a thief's gold.
            rewards: Vec::with_capacity(8),
            relics: Vec::with_capacity(4),
            base_rare_card_chance: 3,
            base_uncommon_card_chance: 37,
            chest: None,
            campfire: None,
            chose_relic: false,
            event: None,
            shop: None,
        }
    }

    /// `new MonsterRoom()` (J:rooms/MonsterRoom.java:15-21).
    pub fn monster_room() -> Room {
        Room {
            class: RoomClass::MonsterRoom,
            phase: RoomPhase::Combat,
            ..Room::none()
        }
    }

    /// `new MonsterRoomElite()` (J:rooms/MonsterRoomElite.java:19-26): `super()`, then
    /// `eliteTrigger = true`, `baseRareCardChance = 10`, `baseUncommonCardChance = 40`. The map
    /// symbol and images are display.
    pub fn monster_room_elite() -> Room {
        Room {
            class: RoomClass::MonsterRoomElite,
            elite_trigger: true,
            base_rare_card_chance: 10,
            base_uncommon_card_chance: 40,
            ..Room::monster_room()
        }
    }

    /// `new MonsterRoomBoss()` (J:rooms/MonsterRoomBoss.java:12-14): `super()`; the map symbol is
    /// display. `eliteTrigger` stays false.
    pub fn monster_room_boss() -> Room {
        Room {
            class: RoomClass::MonsterRoomBoss,
            ..Room::monster_room()
        }
    }

    /// `new TreasureRoom()` (J:rooms/TreasureRoom.java:20-25): `phase = COMPLETE`; the symbol and
    /// images are display. The chest comes at `onPlayerEntry`.
    pub fn treasure_room() -> Room {
        Room {
            class: RoomClass::TreasureRoom,
            phase: RoomPhase::Complete,
            ..Room::none()
        }
    }

    /// `new TreasureRoomBoss()` (J:rooms/TreasureRoomBoss.java:23-32): `CardCrawlGame.nextDungeon
    /// = getNextDungeonName()` (the act after this one, `dungeons::DungeonId::next`, which the
    /// transition builds under `Stop::Never`; any other stop ends the episode there,
    /// `Outcome::ActEnd`); `phase = COMPLETE` ("Blight Chests" is an Act-4 custom mod, off).
    pub fn treasure_room_boss() -> Room {
        Room {
            class: RoomClass::TreasureRoomBoss,
            phase: RoomPhase::Complete,
            ..Room::none()
        }
    }

    /// `new RestRoom()` (J:rooms/RestRoom.java:15-20): `phase = INCOMPLETE`.
    pub fn rest_room() -> Room {
        Room {
            class: RoomClass::RestRoom,
            phase: RoomPhase::Incomplete,
            ..Room::none()
        }
    }

    /// `new EventRoom()` (J:rooms/EventRoom.java:10-15): `phase = EVENT`.
    pub fn event_room() -> Room {
        Room {
            class: RoomClass::EventRoom,
            phase: RoomPhase::Event,
            ..Room::none()
        }
    }

    /// `new NeowRoom(isDone)` (J:neow/NeowRoom.java:8-12): `phase = EVENT`, then `event = new
    /// NeowEvent(isDone); event.onEnterRoom()` (track D's event object).
    pub fn neow_room() -> Room {
        Room {
            class: RoomClass::NeowRoom,
            phase: RoomPhase::Event,
            ..Room::none()
        }
    }

    /// `new ShopRoom()` (J:rooms/ShopRoom.java:20-28): `phase = COMPLETE`, `merchant = null`
    /// (`shopRarityBonus = 6`), `baseRareCardChance = 9`, `baseUncommonCardChance = 37` (the
    /// merchant's `rollRarity`); the map symbol and images are display.
    pub fn shop_room() -> Room {
        Room {
            class: RoomClass::ShopRoom,
            phase: RoomPhase::Complete,
            base_rare_card_chance: 9,
            base_uncommon_card_chance: 37,
            shop: Some(Shop::new()),
            ..Room::none()
        }
    }

    /// `new EmptyRoom()` (J:rooms/EmptyRoom.java:4-6): `phase = COMPLETE`.
    pub fn empty_room() -> Room {
        Room {
            class: RoomClass::EmptyRoom,
            phase: RoomPhase::Complete,
            ..Room::none()
        }
    }

    /// `new VictoryRoom(EventType.HEART)` (J:rooms/VictoryRoom.java:10-13): `phase = EVENT`, the
    /// event type HEART (the only one the Proceed button builds outside the demo).
    pub fn victory_room() -> Room {
        Room {
            class: RoomClass::VictoryRoom,
            phase: RoomPhase::Event,
            ..Room::none()
        }
    }

    /// `new TrueVictoryRoom()` (J:rooms/TrueVictoryRoom.java:11-15): `phase = INCOMPLETE`; the
    /// cutscene is display, and the constructor's `proceedButton.hideInstantly()` is its
    /// builder's (`ui::proceed_button::go_to_true_victory_room`, `dungeons::the_ending`).
    pub fn true_victory_room() -> Room {
        Room {
            class: RoomClass::TrueVictoryRoom,
            phase: RoomPhase::Incomplete,
            ..Room::none()
        }
    }

    /// A new room object of `class`: the constructor Java ran when the map node got its room
    /// (`RoomTypeAssigner`), at the `?` roll (`generateRoom`) or at the boss click.
    pub fn new_of(class: RoomClass) -> Room {
        match class {
            RoomClass::None => Room::none(),
            RoomClass::MonsterRoom => Room::monster_room(),
            RoomClass::MonsterRoomElite => Room::monster_room_elite(),
            RoomClass::MonsterRoomBoss => Room::monster_room_boss(),
            RoomClass::EventRoom => Room::event_room(),
            RoomClass::NeowRoom => Room::neow_room(),
            RoomClass::TreasureRoom => Room::treasure_room(),
            RoomClass::TreasureRoomBoss => Room::treasure_room_boss(),
            RoomClass::RestRoom => Room::rest_room(),
            RoomClass::ShopRoom => Room::shop_room(),
            RoomClass::EmptyRoom => Room::empty_room(),
            RoomClass::VictoryRoom => Room::victory_room(),
            RoomClass::TrueVictoryRoom => Room::true_victory_room(),
        }
    }
}

/// `getCurrRoom().onPlayerEntry()`, dispatched on the room's class.
pub fn on_player_entry(g: &mut Game) {
    match g.room.class {
        RoomClass::MonsterRoom => monster_room::on_player_entry(g),
        RoomClass::MonsterRoomElite => monster_room_elite::on_player_entry(g),
        RoomClass::MonsterRoomBoss => monster_room_boss::on_player_entry(g),
        RoomClass::EventRoom => event_room::on_player_entry(g),
        RoomClass::NeowRoom => neow_room::on_player_entry(g),
        RoomClass::TreasureRoom => treasure_room::on_player_entry(g),
        RoomClass::TreasureRoomBoss => treasure_room_boss::on_player_entry(g),
        RoomClass::RestRoom => rest_room::on_player_entry(g),
        RoomClass::ShopRoom => shop_room::on_player_entry(g),
        RoomClass::EmptyRoom => empty_room::on_player_entry(g),
        RoomClass::VictoryRoom => victory_room::on_player_entry(g),
        RoomClass::TrueVictoryRoom => true_victory_room::on_player_entry(g),
        RoomClass::None => unreachable!("onPlayerEntry into the pre-episode room"),
    }
}

/// `currMapNode.room.update()`: the room stage of a pass (DESIGN §4.3), dispatched on the room's
/// class: the subclasses' overrides call `super.update()` (`abstract_room::update`) first.
pub fn update(g: &mut Game) {
    match g.room.class {
        RoomClass::TreasureRoom => treasure_room::update(g),
        RoomClass::TreasureRoomBoss => treasure_room_boss::update(g),
        RoomClass::RestRoom => rest_room::update(g),
        RoomClass::EventRoom => event_room::update(g),
        RoomClass::NeowRoom => event_room::update(g),
        RoomClass::ShopRoom => shop_room::update(g),
        // VictoryRoom.update (J:rooms/VictoryRoom.java:26-32): SpireHeart's dialog on the way into
        // Act 4 (a run without the keys ends at its entry, `Outcome::Victory`).
        RoomClass::VictoryRoom => victory_room::update(g),
        // TrueVictoryRoom.update (J:rooms/TrueVictoryRoom.java:25-29): never reached, the episode
        // ends at its entry.
        RoomClass::None
        | RoomClass::EmptyRoom
        | RoomClass::TrueVictoryRoom
        | RoomClass::MonsterRoom
        | RoomClass::MonsterRoomElite
        | RoomClass::MonsterRoomBoss => abstract_room::update(g),
    }
}
