//! The `bags` table's cache (schema 1.19; the spec's §2.2). The bags are
//! `sts_engine::next_rooms::next_room_bags` of the game, a function of the public state and
//! history; it costs about 1.03 µs a decision (about 8.7% of an env step, measured in place by
//! `sts_paths::measure_in_situ`), while its inputs move rarely (a room's entry, a purchase, a
//! relic, the HP and gold a fight changes). So the encoder keeps the last bags with the inputs
//! they came from ([`BagsKey`]) and calls the function again only when the key moves.
//!
//! **Exact by its key, a function of the public state.** The key holds everything the function
//! reads (`next_rooms`' module docs), reduced to what can move its result: the act, the stop rule
//! (Act 1's lists under a combat stop), the map's height and boss flag, the floor, the current
//! node and whether the act's first room was chosen, the room's class, the `?` room's monster,
//! shop and treasure chances (their bits; the roll never reads the elite chance, which the env
//! holds hidden), the monster and elite list records, the event, shrine and special event lists'
//! contents (an `EventId` bitset each, with their lengths: the lists hold an event at most once),
//! Tiny Chest's counter, Juzu Bracelet, and **bag 4's conditions** as the engine evaluates them
//! (`events::event_allowed` of each event list entry, `special_event_allowed` of each special
//! one, under `next_rooms::sight_on_entry`; bit `e` for `EventId` index `e`): HP, max HP, gold,
//! the relics the conditions and the entry's projection read (Golden Idol, Maw Bank, Ssserpent
//! Head, Ectoplasm, Bloody Idol, Mark of the Bloom, the relic count) and the deck's curses reach
//! the bags only through them, so a fight's HP moves the key only where it flips one. Equal keys
//! give equal bags whatever the history: [`BagsCache::clear`] (an episode's start) is hygiene and
//! [`BagsCache::copy_from`] (an episode's copy: a search-pool leaf starts from its root's bags)
//! saves calls; neither is needed for exactness. **Builds with debug assertions** (every test, under `opt`) call the function
//! at every hit and assert the cached bags equal it, so an input the function comes to read that
//! the key misses fails the tests instead of going stale.

use sts_engine::Game;
use sts_engine::characters::abstract_player;
use sts_engine::events;
use sts_engine::game::{ListRecord, Stop};
use sts_engine::generated::ids::{EventId, RelicId};
use sts_engine::next_rooms::{NextRoomBags, next_room_bags, sight_on_entry};
use sts_engine::rooms::RoomClass;

// Every event fits a `u64` bitset (bit `e` for `EventId` index `e`).
const _: () = assert!(EventId::ALL.len() <= 64);

/// The `EventId` bitset of `list` (bit `e` for index `e`).
fn id_set(list: &[EventId]) -> u64 {
    let mut set = 0u64;
    for &e in list {
        set |= 1 << e.index();
    }
    // The lists hold an event at most once (each act's constructor and the run's special list
    // add each once), so the set and the length name the list's contents.
    debug_assert_eq!(
        set.count_ones() as usize,
        list.len(),
        "an event listed twice"
    );
    set
}

/// What `next_room_bags` reads, reduced (module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BagsKey {
    act: i32,
    combat_stop: bool,
    map_height: i32,
    at_boss: bool,
    floor: i32,
    node: (i32, i32),
    first_room_chosen: bool,
    room: RoomClass,
    /// The `?` room's monster, shop and treasure chances (bits): what the roll's table reads; the
    /// elite chance is not (only the DeadlyEvents mod reads it), and the env holds it hidden.
    chances: [u32; 3],
    monster: ListRecord,
    elite: ListRecord,
    /// The event, shrine and special event lists: their `EventId` bitsets and lengths.
    lists: [u64; 3],
    lens: [usize; 3],
    tiny_chest_counter: Option<i32>,
    juzu: bool,
    /// Bit `e`: event `e` of the event list (resp. the special list) is allowed.
    conditions: [u64; 2],
}

impl BagsKey {
    /// `g`'s key.
    fn of(g: &Game) -> BagsKey {
        let s = sight_on_entry(g);
        let mut conditions = [0u64; 2];
        for &e in &g.event_list {
            conditions[0] |= (events::event_allowed(g, e, &s) as u64) << e.index();
        }
        for &e in &g.special_one_time_event_list {
            conditions[1] |= (events::special_event_allowed(g, e, &s) as u64) << e.index();
        }
        let tiny_chest_counter =
            abstract_player::get_relic(g, RelicId::TinyChest).map(|i| g.player.relics[i].counter);
        let c = g.event_chances;
        BagsKey {
            act: g.act_num,
            combat_stop: g.cfg.stop == Stop::CombatEnd,
            map_height: g.map.height(),
            at_boss: g.map.at_boss,
            floor: g.floor_num,
            node: g.curr_map_node,
            first_room_chosen: g.first_room_chosen,
            room: g.room.class,
            chances: [c.monster.to_bits(), c.shop.to_bits(), c.treasure.to_bits()],
            monster: g.det.monster,
            elite: g.det.elite,
            lists: [
                id_set(&g.event_list),
                id_set(&g.shrine_list),
                id_set(&g.special_one_time_event_list),
            ],
            lens: [
                g.event_list.len(),
                g.shrine_list.len(),
                g.special_one_time_event_list.len(),
            ],
            tiny_chest_counter,
            juzu: abstract_player::has_relic(g, RelicId::JuzuBracelet),
            conditions,
        }
    }
}

/// The last bags and their key (module docs); allocation-free.
#[derive(Clone, Debug, Default)]
pub struct BagsCache {
    key: Option<BagsKey>,
    bags: NextRoomBags,
    /// Calls of the engine's function since the cache was made (a measure for the tests).
    pub computed: u64,
}

impl BagsCache {
    /// Forgets the bags (an episode's start). Not needed for exactness, the key being a function
    /// of the public state alone: the next call recomputes them.
    pub fn clear(&mut self) {
        self.key = None;
    }

    /// The bags and key of `src` (an episode's copy).
    pub fn copy_from(&mut self, src: &BagsCache) {
        self.key = src.key;
        self.bags = src.bags;
    }

    /// `g`'s bags: the cached ones while the key holds, else the engine's function's.
    pub fn bags(&mut self, g: &Game) -> &NextRoomBags {
        let key = Some(BagsKey::of(g));
        if key != self.key {
            // No key beside half-written rows should the function panic (a caught panic breaks
            // the slot, but its scratch outlives it).
            self.key = None;
            next_room_bags(g, &mut self.bags);
            self.key = key;
            self.computed += 1;
        } else if cfg!(debug_assertions) {
            let mut fresh = NextRoomBags::default();
            next_room_bags(g, &mut fresh);
            assert_eq!(
                fresh, self.bags,
                "the bags' cache went stale: next_room_bags reads an input BagsKey misses"
            );
        }
        &self.bags
    }
}
