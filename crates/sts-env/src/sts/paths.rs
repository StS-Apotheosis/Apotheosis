//! The `paths` table (schema 1.19, docs/research/2026-10-11-map-paths-spec.md §2.1; the route
//! columns, the root and the Wing Boots-aware counts of schema 1.26,
//! docs/research/2026-11-11-map-route-spec.md §2): the current map node (or the root, before the
//! act's first map click) and each MAP option's destination, with what the paths from it to the
//! act's boss hold ([`crate::schema::pa`] documents the columns).
//!
//! It is computed from the observation's own rows: the `map` table's symbols and drawn edges, the
//! `options` table's MAP rows (`ref_row`), `scalars.act` and the final act's columns, the `relics`
//! row of Wing Boots, all written first by [`super::encode::encode`], and where the player stands
//! ([`Standing`]: [`PublicView::current_map_row`], [`PublicView::at_map_root`]). So it is a
//! function of the public state by construction, and the env's slots and the search pool's (which
//! encode through the same function) write the same bytes.
//!
//! **The pass.** The map is layered: every drawn edge goes from row `y` to row `y + 1`, and every
//! node of the act's last row enters the boss (row 14 in Acts 1-3; TheEnding's elite on row 2,
//! whose edge into the boss the map does not draw, as a row-14 node's is not). A backward pass
//! over the rows gives each node its values from its successors' (the nodes its `edges` bits
//! name, or the boss): each value is a lane of a node's minimum or maximum vector ([`Lanes`]), so
//! a node is its successors' lane-wise minimum and maximum ([`Lanes::fold`]) and then its own
//! part ([`finish`]). A lane holds what a *predecessor* needs of the node (values "at or after"
//! it); the node's own columns (values "strictly after" it) come from its successors' fold in
//! the same step and are kept apart as the row's written bytes ([`Out`]). The lanes:
//! - 0-4, the path nodes of each type (MONSTER, ELITE with EMERALD, REST, SHOP, EVENT) from the
//!   node to the boss, the node included;
//! - 5-6, the MONSTER and ELITE nodes from the node to the first REST *at or after* it, the rest
//!   excluded (a REST node has 0 and 0); 7-8, the fights (MONSTER or ELITE nodes) to the first
//!   SHOP and to the first REST at or after it, likewise: [`NONE`] in the minimum lanes (0 in the
//!   maximum ones) when no path reaches one, so a successor without one drops out of the minimum
//!   and the maximum alike. The node's own columns add its own indicator to its successors' fold;
//! - 9-12, the ELITE and REST nodes before the treasure row (rows 1-8: [`TREASURE_ROW`]) and
//!   after it (rows 10-15; every row in TheEnding): the type lanes with the indicator gated by
//!   the node's row. TheEnding is the act's own bit ([`ActShape::ending`], from `scalars.act`),
//!   never read off the number of its rows;
//! - 13-15, over the paths with at least k = 1, 2, 3 more ELITE nodes from the node on (itself
//!   included): the fewest MONSTER nodes (minimum vector) and the most REST nodes (maximum
//!   vector) on one; [`NONE`] and 0 when there is no such path. An ELITE node reads its
//!   successors' lane k - 1 (lane 0 and 2 for k = 1: every path), any other node their lane k;
//! - 16-19, the moves to the first SHOP, REST, ELITE, EVENT at or after the node (0 on one):
//!   the fewest (minimum vector, [`NONE`] when no path meets one) and, when every path meets
//!   one, the most (maximum vector; [`NEVER`], absorbing under the maximum, when some path meets
//!   none: the boss's value). The node's own columns are one more than its successors' fold;
//! - 20 (maximum vector only), the burning elite's node is reachable (the node included);
//! - 21-22 (maximum vector only), the most ELITE nodes after the node on one path whose
//!   predecessor on the path is a REST, and the same plus one on an ELITE node: what a REST
//!   predecessor reads (a REST node's own value is its successors' lane 22, any other node's
//!   their lane 21).
//!
//! **The root** (schema 1.26). Before the act's first map click row 0 is the record of a virtual
//! node below the first row whose successors are the first row's nodes: the first row's lanes
//! folded and finished as a node of no type ([`ensure_root`]). It is no room: `symbol` 0, `row` 0.
//!
//! **Wing Boots** (schema 1.20, the first spec's §2.1b; the counts since 1.26, the route spec's
//! §2.4). With charges left the map screen also offers every other node of the next row
//! (`MapRoomNode.wingedIsConnectedTo`, from any node with an edge into that row,
//! J:map/MapRoomNode.java:99-111), and such a move spends a charge: the relic's counter while
//! above 0 (it starts at 3, a flight spends one, and at 0 `setCounter(-2)` uses it up,
//! J:map/MapRoomNode.java:243-247, J:relics/WingBoots.java:20-26), read from the observation's
//! `relics` row. The boss click and the first row's are never flights. Two things count it:
//! - the green key: per node the fewest flights on a path to the burning elite's node
//!   ([`compute_flights`]: a drawn edge costs 0, a move to any other node of the next row 1),
//!   compared with the charges left;
//! - every count column (since 1.26; until 1.25 they were the drawn paths' whatever the relic):
//!   a row's counts are over the paths with at most as many flights as the row's charges. A
//!   node's record at `c` charges is its own part on the fold of its drawn successors' records
//!   at `c` and, for `c > 0`, of **every** node of the next row at `c - 1` (one lane-wise
//!   aggregate per row and charge count: a flight lands on any of them; folding a drawn
//!   successor's `c - 1` record again changes nothing, its paths being among those at `c`).
//!   [`ensure_wing`] computes the records at 1, 2 and 3 charges, only while a charged relic is
//!   held, into a box of their own ([`Wing`]: made at a slot's first charged decision), so a
//!   game without the relic pays neither the time nor the memory.
//!
//! A row's charges: row 0 (the root too) the relic's charges now; a MAP option's destination the
//! charges after that move (one fewer when `needs_wing`: the current node has no drawn edge to
//! it). At most [`MAX_CHARGES`] count (the relic never holds more).
//!
//! A node's type is its symbol in the `map` table: an unvisited `?` is EVENT whatever it resolves
//! to; the current node, once entered, is the room it resolved to, as `map` shows it (the engine
//! replaces the node's room as Java does; Java's `setMapSymbol("?")` is display, and the engine
//! keeps no record of it).
//!
//! **Cost** (the specs allow the env's step rate to drop by about 2%). The records live in the
//! encoder's scratch ([`PathsScratch`], boxed at an env's first map row; no allocation per step)
//! with the `map` rows they were computed from: a node's values depend only on the symbols and
//! edges of the nodes after it, so the records stay valid while those bytes do (a `dyn` change
//! never matters; the map is fixed for the act but for a `?` the player enters, whose symbol
//! becomes its room's). A decision computes only the records it lacks: the nodes it shows (row
//! 0, the MAP options; the root shows the first row, so the whole map) and every node after them
//! that is not computed yet, found by a forward pass over per-row bitmasks; records are closed
//! under successors. So an env's own slot computes each node at most once per act (once more
//! after a `?` changes a symbol). A decision reads only the written bytes of the nodes it shows
//! ([`PathsScratch::rows`]); the lanes are touched when a record is computed. The records under
//! Wing Boots' charges need every node of the rows above the lowest row shown: computed once per
//! map from that row up (again from a lower row if one is ever shown, which play never does:
//! the player moves up), with the lanes at 1-3 charges on the stack.
//! A search-pool slot rarely encodes the same map twice in a row, so pool slots
//! (`EnvGame::mark_pool_slot`) keep the records per worker thread instead
//! ([`write_per_thread`]), whose consecutive leaves mostly share a root and so a map; a miss
//! computes what the decision shows from there on (in a fight, the current node's descendants).
//! Measured at schema 1.19 (`sts_paths::measure_in_situ`, release) the pass cost about 0.9% of a
//! run episode's step; with the bags, the env's step rate on run episodes (`sts_train.bench`,
//! 1,024 envs) fell 4.5% on one thread and 5.6% on eight against main, the per-env state's cold
//! memory for the most part: accepted for the map-encoding experiment (notes/design.md). Schema
//! 1.26's numbers are in notes/design.md "Map route features in the env".
//!
//! [`PublicView::current_map_row`]: super::view::PublicView::current_map_row
//! [`PublicView::at_map_root`]: super::view::PublicView::at_map_root

use super::view::{OPTION_KIND_MAP, ROOM_SYMBOL_EMERALD};
use crate::buffers::ObsRow;
use crate::layout::OPTION_ROWS;
use crate::schema::{
    GREEN_KEY_HELD, GREEN_KEY_OFF, GREEN_KEY_REACHABLE, GREEN_KEY_UNREACHABLE, MAP_COLS, MAP_ROWS,
    OPTION_COLS, PATH_COLS, PATH_ROWS, RELIC_COLS, mp, oc, pa, rc, sc,
};
use sts_engine::generated::ids::RelicId;
use sts_engine::map::{MAP_HEIGHT, MAP_WIDTH};

/// "No path reaches one" in a minimum lane.
pub const NONE: u8 = u8::MAX;
/// "Some path meets none" in a moves-to-the-first maximum lane (absorbing under the maximum).
const NEVER: u8 = u8::MAX;
/// `flights_to_burning` where no path reaches the burning elite (or the map has none).
pub const UNREACHABLE: u8 = u8::MAX;
/// The most Wing Boots charges the counts tell apart (the relic's three; a larger counter, which
/// the game never sets, reads as three).
pub const MAX_CHARGES: u8 = 3;
/// The lanes of a node's vectors (module docs).
const LANES: usize = 24;
const TYPES: usize = 5;
const MONSTER: usize = 0;
const REST: usize = 2;
const TO_REST_MONSTER: usize = 5;
const TO_REST_ELITE: usize = 6;
const SHOP_FIGHTS: usize = 7;
const CAMPFIRE_FIGHTS: usize = 8;
const EARLY_ELITE: usize = 9;
const EARLY_REST: usize = 10;
const LATE_ELITE: usize = 11;
const LATE_REST: usize = 12;
/// Lanes 13-15: at least 1, 2, 3 more ELITE nodes.
const ELITE_K: usize = 13;
/// Lanes 16-19: the moves to the first SHOP, REST, ELITE, EVENT at or after.
const NEXT: usize = 16;
const BURNING: usize = 20;
const RESTED: usize = 21;
const RESTED_FROM_REST: usize = 22;
/// The first lane the minimum vector does not use (20-23 are the maximum vector's alone).
const LO_LANES: usize = BURNING;
/// The boss node's `map` row.
const BOSS: usize = MAP_ROWS - 1;
/// The boss node's `row` (1-based): Java's `(-1, 15)`, one past Acts 1-3's last row, in every act.
const BOSS_NODE_ROW: u8 = (sts_engine::map::BOSS_NODE.1 + 1) as u8;
const WIDTH: usize = MAP_WIDTH as usize;
const ROW_BITS: u128 = (1 << WIDTH) - 1;
const MAP_BYTES: usize = MAP_ROWS * MAP_COLS;
/// The last row of TheEnding's map that holds a node on a path (its elite, which enters the boss;
/// `dungeon_map_screen::boss_row`).
const THE_ENDING_LAST_ROW: usize = 2;
/// The treasure row of Acts 1-3 (0-based; row 9): the generator makes row index 8 chests alone
/// (J:dungeons/AbstractDungeon.java:526-531), so the `early_*` columns count the rows before it
/// and the `late_*` ones the rows after it, by the row's number.
const TREASURE_ROW: usize = 8;
/// "No row" (the records under Wing Boots' charges: nothing computed).
const NO_ROW: usize = usize::MAX;

/// The count columns of a `paths` row as the records keep them: columns 4..=18 (`end_*`,
/// `rest_*`, `rest_none`), then 22..=47 (schema 1.26's), "none" already written as 0.
const OUT: usize = OLD_COUNTS + (PATH_COLS - pa::NEXT_SHOP_MIN);
const OLD_COUNTS: usize = pa::REST_NONE + 1 - pa::END_MONSTER_MIN;
type Out = [u8; OUT];
// The two runs of count columns, with `green_key`, `needs_wing` and `flights_to_burning` between.
const _: () = assert!(pa::REST_NONE + 4 == pa::NEXT_SHOP_MIN && pa::NAMED == PATH_COLS);

/// The place of `paths` column `col` (a count column) in an [`Out`].
const fn o(col: usize) -> usize {
    if col <= pa::REST_NONE {
        col - pa::END_MONSTER_MIN
    } else {
        col - pa::NEXT_SHOP_MIN + OLD_COUNTS
    }
}

/// The boss's count columns: nothing of any type, no rest after it.
const BOSS_OUT: Out = {
    let mut out = [0; OUT];
    out[o(pa::REST_NONE)] = 1;
    out
};

/// One node's lanes (module docs): what a predecessor folds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lanes {
    lo: [u8; LANES],
    hi: [u8; LANES],
}

impl Lanes {
    const ZERO: Lanes = Lanes {
        lo: [0; LANES],
        hi: [0; LANES],
    };
    /// Nothing folded yet: the identity of [`Lanes::fold`].
    const START: Lanes = Lanes {
        lo: [NONE; LANES],
        hi: [0; LANES],
    };
    /// The boss: nothing of any type, no rest, shop, elite or event at or after it (so every
    /// path through it "never" meets one), no burning elite.
    const BOSS: Lanes = {
        let mut l = Lanes::ZERO;
        let mut k = TO_REST_MONSTER;
        while k <= CAMPFIRE_FIGHTS {
            l.lo[k] = NONE;
            k += 1;
        }
        let mut k = ELITE_K;
        while k < NEXT + 4 {
            l.lo[k] = NONE;
            k += 1;
        }
        let mut k = NEXT;
        while k < NEXT + 4 {
            l.hi[k] = NEVER;
            k += 1;
        }
        l
    };

    /// The lane-wise minimum and maximum with a successor's lanes.
    #[inline]
    fn fold(&mut self, t: &Lanes) {
        for k in 0..LANES {
            self.lo[k] = self.lo[k].min(t.lo[k]);
            self.hi[k] = self.hi[k].max(t.hi[k]);
        }
    }
}

/// The records under Wing Boots' charges (module docs, "Wing Boots"): the count columns of every
/// node from row `from` up at 1, 2 and 3 charges, for the scratch's key. Boxed at the first
/// charged decision of the scratch.
#[derive(Clone, Debug)]
struct Wing {
    /// The lowest row computed ([`NO_ROW`]: none); the root's rows with row 0.
    from: usize,
    rows: [[Out; MAP_ROWS]; MAX_CHARGES as usize],
    root: [Out; MAX_CHARGES as usize],
}

impl Wing {
    fn boxed() -> Box<Wing> {
        Box::new(Wing {
            from: NO_ROW,
            rows: [[[0; OUT]; MAP_ROWS]; MAX_CHARGES as usize],
            root: [[0; OUT]; MAX_CHARGES as usize],
        })
    }
}

/// The pass's per-node records and the `map` rows they belong to (the encoder's scratch: no
/// allocation per step; module docs, "Cost").
#[derive(Clone, Debug)]
pub struct PathsScratch {
    /// The `map` rows the records were computed from (only their symbols and edges count) and
    /// the act's shape (its last row, whether it is TheEnding).
    key: [u8; MAP_BYTES],
    act: ActShape,
    /// Bit `r`: node `r`'s record is computed (closed under successors; the boss's from the
    /// key's first use).
    done: u128,
    /// The root's count columns (drawn edges), valid with `root_done` for the key's map.
    root: Out,
    root_done: bool,
    /// The fewest Wing Boots flights from each node to the burning elite's ([`compute_flights`];
    /// [`UNREACHABLE`] for none) and from the root (the least of the first row's), valid with
    /// `flights_done` for the key's map.
    flights: [u8; MAP_ROWS],
    root_flights: u8,
    flights_done: bool,
    /// Records computed since the scratch was made (a measure for the tests): a node's drawn-edge
    /// record counts one, and so does each of its records under Wing Boots' charges.
    pub computed: u64,
    /// Each node's count columns over its drawn paths: what a decision reads.
    rows: [Out; MAP_ROWS],
    /// Each node's lanes over its drawn paths: what the pass reads.
    lanes: [Lanes; MAP_ROWS],
    /// The records under Wing Boots' charges, once a charged relic was held.
    wing: Option<Box<Wing>>,
}

impl PathsScratch {
    const EMPTY: PathsScratch = PathsScratch {
        key: [0; MAP_BYTES],
        act: ActShape {
            last: 0,
            ending: false,
        },
        done: 0,
        root: [0; OUT],
        root_done: false,
        flights: [UNREACHABLE; MAP_ROWS],
        root_flights: UNREACHABLE,
        flights_done: false,
        computed: 0,
        rows: [[0; OUT]; MAP_ROWS],
        lanes: [Lanes::ZERO; MAP_ROWS],
        wing: None,
    };

    /// Whether the records under Wing Boots' charges were ever made (the tests: a game without a
    /// charged relic makes none).
    pub fn has_wing_records(&self) -> bool {
        self.wing.is_some()
    }
}

impl Default for PathsScratch {
    fn default() -> Self {
        PathsScratch::EMPTY
    }
}

thread_local! {
    /// The search pool's records ([`write_per_thread`]): one per worker thread, boxed on the
    /// thread's first use (the thread-local itself stays a pointer: the extension module is
    /// `dlopen`ed, and glibc's static TLS reserve has no room for the records' kilobytes).
    static THREAD_PATHS: std::cell::RefCell<Option<Box<PathsScratch>>> =
        const { std::cell::RefCell::new(None) };
}

/// Whether two `map` rows have the same symbols and edges (their `dyn` bytes ignored): eight
/// bytes at a time, the `dyn` bytes masked out (every third byte from 2; the pattern repeats
/// every 24 bytes), then the rows left over.
// `same_shape`'s masks assume three columns with `dyn` last.
const _: () = assert!(MAP_COLS == 3 && mp::SYMBOL == 0 && mp::EDGES == 1 && mp::DYN == 2);

fn same_shape(a: &[u8], b: &[u8]) -> bool {
    const MASK: [u64; 3] = [
        0xFFFF_00FF_FF00_FFFF,
        0xFF00_FFFF_00FF_FF00,
        0x00FF_FF00_FFFF_00FF,
    ];
    debug_assert!(a.len() == MAP_BYTES && b.len() == MAP_BYTES);
    let whole = MAP_BYTES / 24 * 24;
    let word = |x: &[u8], i: usize| u64::from_le_bytes(x[i..i + 8].try_into().unwrap());
    let mut diff = 0u64;
    let mut i = 0;
    while i < whole {
        for (w, m) in MASK.iter().enumerate() {
            diff |= (word(a, i + 8 * w) ^ word(b, i + 8 * w)) & m;
        }
        i += 24;
    }
    let (rest_a, rest_b) = (
        a[whole..].as_chunks::<MAP_COLS>().0,
        b[whole..].as_chunks::<MAP_COLS>().0,
    );
    for (x, y) in rest_a.iter().zip(rest_b) {
        diff |= ((x[mp::SYMBOL] ^ y[mp::SYMBOL]) | (x[mp::EDGES] ^ y[mp::EDGES])) as u64;
    }
    diff == 0
}

/// What a symbol is (`E_ROOM_SYMBOL` code → bits): its type (TREASURE, BOSS and NONE are none of
/// the five) and the burning elite.
// `KIND[symbol & 15]` reads every `E_ROOM_SYMBOL` code as itself.
const _: () = assert!(crate::schema::E_ROOM_SYMBOL.n <= 16);
const K_MONSTER: u8 = 1;
const K_ELITE: u8 = 2;
const K_REST: u8 = 4;
const K_SHOP: u8 = 8;
const K_EVENT: u8 = 16;
const K_BURNING: u8 = 32;

const KIND: [u8; 16] = {
    use super::view::{
        ROOM_SYMBOL_ELITE, ROOM_SYMBOL_EVENT, ROOM_SYMBOL_MONSTER, ROOM_SYMBOL_REST,
        ROOM_SYMBOL_SHOP,
    };
    let mut t = [0u8; 16];
    t[ROOM_SYMBOL_MONSTER as usize] = K_MONSTER;
    t[ROOM_SYMBOL_ELITE as usize] = K_ELITE;
    t[ROOM_SYMBOL_EMERALD as usize] = K_ELITE | K_BURNING;
    t[ROOM_SYMBOL_REST as usize] = K_REST;
    t[ROOM_SYMBOL_SHOP as usize] = K_SHOP;
    t[ROOM_SYMBOL_EVENT as usize] = K_EVENT;
    t
};

/// What the pass needs of the act beside its `map` rows: the last row (0-based; its nodes enter
/// the boss) and whether the act is TheEnding, which has no treasure row (every row counts as
/// "late": the `early_*` and `late_*` columns). The two are given apart, never one read off
/// the other: a hand-built map of three rows under Acts 1-3's rule is no TheEnding. Part of the
/// records' key ([`PathsScratch`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActShape {
    /// The act's last row: 14 in Acts 1-3, 2 in TheEnding (its elite's).
    pub last: usize,
    /// TheEnding: no row is "early".
    pub ending: bool,
}

impl ActShape {
    /// The shape of the act `act` (`scalars.act`): 4 is TheEnding.
    pub fn of(act: i32) -> ActShape {
        if act == 4 {
            ActShape {
                last: THE_ENDING_LAST_ROW,
                ending: true,
            }
        } else {
            ActShape {
                last: MAP_HEIGHT as usize - 1,
                ending: false,
            }
        }
    }
}

/// The nodes on row `y + 1` that node `(x, y)`'s drawn edges reach (bit `x'`). Every drawn edge
/// reaches a node: the generator draws edges along paths only, so the destination has edges
/// and a room, and the `map` table shows it (the brute-force test asserts it of every edge).
fn successors(map: &[u8], y: usize, x: usize) -> u128 {
    let edges = map[(y * WIDTH + x) * MAP_COLS + mp::EDGES] as u128 & 7;
    // Bit d is the edge to (x - 1 + d, y + 1).
    ((edges << x) >> 1) & ROW_BITS
}

/// The nodes of `map`'s rows `from..=last` (bit `r` for `map` row `r`).
fn nodes_from(map: &[u8], from: usize, last: usize) -> u128 {
    let mut nodes = 0u128;
    for r in from * WIDTH..(last + 1) * WIDTH {
        nodes |= ((map[r * MAP_COLS + mp::SYMBOL] != 0) as u128) << r;
    }
    nodes
}

/// Makes the drawn-edge records of the nodes in `want` (bit `r` for `map` row `r`: nodes on rows
/// `0..=act.last` and the boss) valid for `map` (a `map` table row) of the act `act`, computing
/// the ones missing and every uncomputed node after them (module docs). A new map, or the same
/// rows under another shape, forgets every record of the old one (the root's and the ones under
/// Wing Boots' charges too).
fn ensure(map: &[u8], act: ActShape, want: u128, s: &mut PathsScratch) {
    debug_assert_eq!(map.len(), MAP_BYTES);
    let last = act.last;
    if s.act != act || !same_shape(&s.key, map) {
        s.key.copy_from_slice(map);
        s.act = act;
        s.lanes[BOSS] = Lanes::BOSS;
        s.rows[BOSS] = BOSS_OUT;
        s.done = 1 << BOSS;
        s.flights_done = false;
        s.root_done = false;
        if let Some(w) = &mut s.wing {
            w.from = NO_ROW;
        }
    }
    // Nodes lie on rows `0..=last`, the boss on its own row.
    let rows = ((1u128 << ((last + 1) * WIDTH)) - 1) | 1 << BOSS;
    debug_assert_eq!(
        want & !rows,
        0,
        "wanted map rows past row {last}: {want:#x}"
    );
    let mut todo = want & rows & !s.done;
    if todo == 0 {
        return;
    }
    // Forward: everything after the wanted nodes that is not computed.
    for y in 0..last {
        let mut row = (todo >> (y * WIDTH)) & ROW_BITS;
        while row != 0 {
            let x = row.trailing_zeros() as usize;
            row &= row - 1;
            todo |= successors(map, y, x) << ((y + 1) * WIDTH);
        }
        todo &= !s.done;
    }
    // Backward: each node from its successors, all computed by then.
    for y in (0..=last).rev() {
        let mut row = (todo >> (y * WIDTH)) & ROW_BITS;
        while row != 0 {
            let x = row.trailing_zeros() as usize;
            row &= row - 1;
            let r = y * WIDTH + x;
            (s.lanes[r], s.rows[r]) = node_from(map, &s.lanes, y, x, act);
            s.computed += 1;
        }
    }
    s.done |= todo;
}

/// Node `(x, y)`'s drawn-edge record from its successors' (computed).
fn node_from(
    map: &[u8],
    lanes: &[Lanes; MAP_ROWS],
    y: usize,
    x: usize,
    act: ActShape,
) -> (Lanes, Out) {
    let sym = map[(y * WIDTH + x) * MAP_COLS + mp::SYMBOL];
    debug_assert!(sym != 0, "map row {} is no node", y * WIDTH + x);
    let mut f = Lanes::START;
    if y == act.last {
        f.fold(&Lanes::BOSS);
    } else {
        let mut next = successors(map, y, x);
        // A node on a path below the last row has a drawn edge; one without would be a dead end
        // (never generated): its paths end at it.
        debug_assert!(next != 0, "map node ({x}, {y}) has no successor");
        if next == 0 {
            f.fold(&Lanes::BOSS);
        }
        while next != 0 {
            let nx = next.trailing_zeros() as usize;
            next &= next - 1;
            f.fold(&lanes[(y + 1) * WIDTH + nx]);
        }
    }
    finish(&f, sym, y, act)
}

/// A node's record from the fold `f` of its successors' lanes (never empty: the boss's at
/// least): its own lanes, for its predecessors, and its count columns (module docs, the lanes).
/// `sym` is its symbol (0: the root, a node of no type), `y` its row, `act` the act's shape (the
/// one thing read of it here: whether it is TheEnding).
fn finish(f: &Lanes, sym: u8, y: usize, act: ActShape) -> (Lanes, Out) {
    let kind = KIND[sym as usize & 15];
    let is = |k: u8| (kind & k != 0) as u8;
    let (m, e, r, sh, q) = (
        is(K_MONSTER),
        is(K_ELITE),
        is(K_REST),
        is(K_SHOP),
        is(K_EVENT),
    );
    // A fight is a MONSTER or an ELITE node (a node is one type at most).
    let fight = m | e;
    let mut l = *f;
    let mut out = [0u8; OUT];
    // The types to the boss, the node included.
    for (t, own) in [m, e, r, sh, q].into_iter().enumerate() {
        debug_assert!(t < TYPES);
        l.lo[t] = f.lo[t].saturating_add(own);
        l.hi[t] = f.hi[t].saturating_add(own);
        out[o(pa::END_MONSTER_MIN) + 2 * t] = l.lo[t];
        out[o(pa::END_MONSTER_MAX) + 2 * t] = l.hi[t];
    }
    // To the first REST strictly after the node (its own columns): the successors' at-or-after
    // lanes plus the node; then at or after it: a REST is its own first rest.
    let to_rest = [
        (TO_REST_MONSTER, m, pa::REST_MONSTER_MIN),
        (TO_REST_ELITE, e, pa::REST_ELITE_MIN),
        (CAMPFIRE_FIGHTS, fight, pa::CAMPFIRE_FIGHTS_MIN),
    ];
    if f.lo[TO_REST_MONSTER] == NONE {
        debug_assert!(f.lo[TO_REST_ELITE] == NONE && f.lo[CAMPFIRE_FIGHTS] == NONE);
        out[o(pa::REST_NONE)] = 1;
        for (k, _, _) in to_rest {
            (l.lo[k], l.hi[k]) = (NONE, 0);
        }
    } else {
        for (k, own, col) in to_rest {
            l.lo[k] = f.lo[k].saturating_add(own);
            l.hi[k] = f.hi[k].saturating_add(own);
            (out[o(col)], out[o(col + 1)]) = (l.lo[k], l.hi[k]);
        }
    }
    if r == 1 {
        for (k, _, _) in to_rest {
            (l.lo[k], l.hi[k]) = (0, 0);
        }
    }
    // To the first SHOP, likewise.
    if f.lo[SHOP_FIGHTS] == NONE {
        (l.lo[SHOP_FIGHTS], l.hi[SHOP_FIGHTS]) = (NONE, 0);
    } else {
        l.lo[SHOP_FIGHTS] = f.lo[SHOP_FIGHTS].saturating_add(fight);
        l.hi[SHOP_FIGHTS] = f.hi[SHOP_FIGHTS].saturating_add(fight);
        out[o(pa::SHOP_FIGHTS_MIN)] = l.lo[SHOP_FIGHTS];
        out[o(pa::SHOP_FIGHTS_MAX)] = l.hi[SHOP_FIGHTS];
    }
    if sh == 1 {
        (l.lo[SHOP_FIGHTS], l.hi[SHOP_FIGHTS]) = (0, 0);
    }
    // Before and after the treasure row, by the row's number (TheEnding: every row is "late";
    // the act says so itself, the number of its rows does not).
    let ending = act.ending;
    let early = (!ending && y < TREASURE_ROW) as u8;
    let late = (ending || y > TREASURE_ROW) as u8;
    for (k, own, col) in [
        (EARLY_ELITE, e & early, pa::EARLY_ELITE_MIN),
        (EARLY_REST, r & early, pa::EARLY_REST_MIN),
        (LATE_ELITE, e & late, pa::LATE_ELITE_MIN),
        (LATE_REST, r & late, pa::LATE_REST_MIN),
    ] {
        l.lo[k] = f.lo[k].saturating_add(own);
        l.hi[k] = f.hi[k].saturating_add(own);
        (out[o(col)], out[o(col + 1)]) = (l.lo[k], l.hi[k]);
    }
    // The paths with at least k + 1 more ELITE nodes: an ELITE node needs k more of its
    // successors (none more for k = 0: every path, the type lanes), any other node k + 1.
    for k in 0..3 {
        let (monsters, rests) = if e == 0 {
            (f.lo[ELITE_K + k], f.hi[ELITE_K + k])
        } else if k == 0 {
            (f.lo[MONSTER], f.hi[REST])
        } else {
            (f.lo[ELITE_K + k - 1], f.hi[ELITE_K + k - 1])
        };
        if monsters == NONE {
            (l.lo[ELITE_K + k], l.hi[ELITE_K + k]) = (NONE, 0);
        } else {
            l.lo[ELITE_K + k] = monsters.saturating_add(m);
            l.hi[ELITE_K + k] = rests.saturating_add(r);
            out[o(pa::ELITE1_MONSTER_MIN) + k] = l.lo[ELITE_K + k];
            out[o(pa::ELITE1_REST_MAX) + k] = l.hi[ELITE_K + k];
        }
    }
    // The moves to the first SHOP, REST, ELITE, EVENT: strictly after the node one more than its
    // successors' (`NONE` and `NEVER` saturate in place); at or after it, 0 on one.
    const NEXT_MAX: [Option<usize>; 4] = [
        Some(pa::NEXT_SHOP_MAX),
        Some(pa::NEXT_REST_MAX),
        Some(pa::NEXT_ELITE_MAX),
        None,
    ];
    for (i, own) in [sh, r, e, q].into_iter().enumerate() {
        let fewest = f.lo[NEXT + i].saturating_add(1);
        let most = f.hi[NEXT + i].saturating_add(1);
        out[o(pa::NEXT_SHOP_MIN) + i] = if fewest == NONE { 0 } else { fewest };
        if let Some(col) = NEXT_MAX[i] {
            out[o(col)] = if most == NEVER { 0 } else { most };
        }
        (l.lo[NEXT + i], l.hi[NEXT + i]) = if own == 1 { (0, 0) } else { (fewest, most) };
    }
    // The burning elite, reachable from here.
    l.hi[BURNING] = f.hi[BURNING] | is(K_BURNING);
    // The elites fought right after a rest: a REST reads its successors as their predecessor.
    let rested = if r == 1 {
        f.hi[RESTED_FROM_REST]
    } else {
        f.hi[RESTED]
    };
    out[o(pa::RESTED_ELITE_MAX)] = rested;
    l.hi[RESTED] = rested;
    l.hi[RESTED_FROM_REST] = rested.saturating_add(e);
    // The lanes neither vector uses hold 0.
    l.lo[LO_LANES..].fill(0);
    l.hi[RESTED_FROM_REST + 1..].fill(0);
    (l, out)
}

/// The root's drawn-edge count columns for `map` (the first row's records computed): the first
/// row's nodes folded and finished as a node of no type (module docs, "The root"). Nothing when
/// the first row holds no node.
fn ensure_root(map: &[u8], act: ActShape, s: &mut PathsScratch) {
    if s.root_done {
        return;
    }
    let mut f = Lanes::START;
    let mut row = nodes_from(map, 0, 0);
    debug_assert!(row != 0 && row & !s.done == 0, "the first row not computed");
    while row != 0 {
        let x = row.trailing_zeros() as usize;
        row &= row - 1;
        f.fold(&s.lanes[x]);
    }
    s.root = finish(&f, 0, 0, act).1;
    s.root_done = true;
}

/// Makes the records under Wing Boots' charges (1 to [`MAX_CHARGES`]) of every node of `map` from
/// row `from` up valid (and the root's, with row 0): module docs, "Wing Boots". Backward over the
/// rows, a node at `c` charges from its drawn successors at `c` and the next row's aggregate at
/// `c - 1`; the lanes of the row above stay on the stack, so a row below the lowest one computed
/// starts the pass again from the top (never in play: the player moves up).
fn ensure_wing(map: &[u8], act: ActShape, from: usize, s: &mut PathsScratch) {
    if s.wing.as_ref().is_some_and(|w| w.from <= from) {
        return;
    }
    let last = act.last;
    // Every node from `from` up over its drawn paths: the records at no charge.
    ensure(map, act, nodes_from(map, from, last), s);
    let PathsScratch {
        lanes,
        wing,
        computed,
        ..
    } = s;
    let w = wing.get_or_insert_with(Wing::boxed);
    const C: usize = MAX_CHARGES as usize;
    // The row above: each node's lanes at 1..=C charges, and the row's aggregate at 0..=C.
    let mut next = [[Lanes::START; WIDTH]; C];
    let mut next_all = [Lanes::START; C + 1];
    for y in (from..=last).rev() {
        let mut cur = [[Lanes::START; WIDTH]; C];
        let mut all = [Lanes::START; C + 1];
        let mut row = nodes_from(map, y, y) >> (y * WIDTH);
        while row != 0 {
            let x = row.trailing_zeros() as usize;
            row &= row - 1;
            let r = y * WIDTH + x;
            let sym = map[r * MAP_COLS + mp::SYMBOL];
            all[0].fold(&lanes[r]);
            // A flight needs an edge into the next row (`wingedIsConnectedTo`): every node below
            // the last row has one; the last row's enter the boss alone.
            let drawn = if y == last { 0 } else { successors(map, y, x) };
            for c in 1..=C {
                let mut f = Lanes::START;
                if drawn == 0 {
                    f.fold(&Lanes::BOSS);
                } else {
                    let mut next_nodes = drawn;
                    while next_nodes != 0 {
                        let nx = next_nodes.trailing_zeros() as usize;
                        next_nodes &= next_nodes - 1;
                        f.fold(&next[c - 1][nx]);
                    }
                    f.fold(&next_all[c - 1]);
                }
                let (l, out) = finish(&f, sym, y, act);
                cur[c - 1][x] = l;
                all[c].fold(&l);
                w.rows[c - 1][r] = out;
                *computed += 1;
            }
        }
        (next, next_all) = (cur, all);
    }
    if from == 0 && nodes_from(map, 0, 0) != 0 {
        // The root at 1..=C charges: the first row's aggregate at the same charges (no flight).
        for (root, all) in w.root.iter_mut().zip(&next_all[1..]) {
            *root = finish(all, 0, 0, act).1;
        }
    }
    w.from = from;
}

/// The pass over every node of `map` (a `map` table row) of the act `act`, the root and
/// every charge count: [`node_row`] and [`root_row`] then read any of them (the tests' entry;
/// [`write`] computes only what a decision shows).
pub fn compute(map: &[u8], act: ActShape, s: &mut PathsScratch) {
    ensure(map, act, nodes_from(map, 0, act.last) | 1 << BOSS, s);
    compute_flights(map, act.last, s);
    if nodes_from(map, 0, 0) != 0 {
        ensure_root(map, act, s);
    }
    ensure_wing(map, act, 0, s);
}

/// The fewest Wing Boots flights from every node of `map` (a `map` table row whose last row is
/// `last`) to the burning elite's node (EMERALD), into `s` once per map (module docs, "Wing
/// Boots"): backward over the rows, a node's is 0 on the burning elite, else the least of its
/// drawn successors' and one more than the least of the next row's (a flight reaches any node
/// of it); the last row's nodes enter only the boss, which reaches none. The root's is the least
/// of the first row's (its click is no flight).
fn compute_flights(map: &[u8], last: usize, s: &mut PathsScratch) {
    if s.flights_done {
        return;
    }
    s.flights[BOSS] = UNREACHABLE;
    let mut next_row_min = UNREACHABLE;
    for y in (0..=last).rev() {
        let mut row_min = UNREACHABLE;
        for x in 0..WIDTH {
            let r = y * WIDTH + x;
            let sym = map[r * MAP_COLS + mp::SYMBOL];
            if sym == 0 {
                continue;
            }
            let f = if sym as i32 == ROOM_SYMBOL_EMERALD {
                0
            } else if y == last {
                UNREACHABLE
            } else {
                let mut f = next_row_min.saturating_add(1);
                let mut next = successors(map, y, x);
                while next != 0 {
                    let nx = next.trailing_zeros() as usize;
                    next &= next - 1;
                    f = f.min(s.flights[(y + 1) * WIDTH + nx]);
                }
                f
            };
            s.flights[r] = f;
            row_min = row_min.min(f);
        }
        next_row_min = row_min;
    }
    s.root_flights = next_row_min;
    s.flights_done = true;
}

/// How the `green_key` and `flights_to_burning` columns read (module docs, "Wing Boots").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Green {
    /// Every node's `green_key` (OFF without the final act, HELD with the emerald key), its
    /// `flights_to_burning` 0.
    All(u8),
    /// Reachable (REACHABLE, else UNREACHABLE) when a node's fewest flights are at most these
    /// charges, before a row's own move.
    Charges(u8),
}

/// The `paths` row of the node at `map` row `r` from the records (computed for `map`: the
/// drawn-edge ones, and the ones under charges when the row has charges left): `act` is the
/// act's shape, `green` the `green_key` code every node shares when one does (OFF, HELD;
/// otherwise [`GREEN_KEY_REACHABLE`] or [`GREEN_KEY_UNREACHABLE`] per node), `charges` Wing
/// Boots' charges before the row's own move, which spends one when `needs_wing`.
#[allow(clippy::too_many_arguments)]
pub fn node_row(
    map: &[u8],
    s: &PathsScratch,
    r: usize,
    act: ActShape,
    green: Green,
    charges: u8,
    needs_wing: bool,
    out: &mut [u8],
) {
    debug_assert_eq!(out.len(), PATH_COLS);
    debug_assert!(
        s.done >> r & 1 == 1 && s.act == act,
        "map row {r} not computed"
    );
    out[pa::EXISTS] = 1;
    out[pa::SYMBOL] = map[r * MAP_COLS + mp::SYMBOL];
    if r == BOSS {
        // Java's boss node `(-1, 15)` in every act, TheEnding's included: row 16, as a boss MAP
        // option's `p1` (15) and the `map` table's boss row read it.
        out[pa::ROW] = BOSS_NODE_ROW;
        out[pa::TO_BOSS] = 0;
    } else {
        let y = r / WIDTH;
        out[pa::ROW] = (y + 1) as u8;
        out[pa::TO_BOSS] = (act.last + 1 - y) as u8;
    }
    // The counts over the paths the charges left after the row's move allow.
    let left = charges.saturating_sub(needs_wing as u8).min(MAX_CHARGES) as usize;
    let counts = if left == 0 || r == BOSS {
        &s.rows[r]
    } else {
        let w = s.wing.as_deref().expect("the records under charges");
        debug_assert!(
            w.from <= r / WIDTH,
            "map row {r} not computed under charges"
        );
        &w.rows[left - 1][r]
    };
    put_counts(counts, out);
    out[pa::NEEDS_WING] = needs_wing as u8;
    out[pa::GREEN_KEY] = green_code(s, r, green, needs_wing);
    out[pa::FLIGHTS_TO_BURNING] = match green {
        Green::All(_) => 0,
        Green::Charges(_) => s.flights[r],
    };
}

/// A record's count columns into a `paths` row.
fn put_counts(counts: &Out, out: &mut [u8]) {
    out[pa::END_MONSTER_MIN..=pa::REST_NONE].copy_from_slice(&counts[..OLD_COUNTS]);
    out[pa::NEXT_SHOP_MIN..].copy_from_slice(&counts[OLD_COUNTS..]);
}

/// The root's `paths` row from the records (computed for the map, the root's among them): the
/// act's shape is `act`; `green` and `charges` as [`node_row`]'s (the root's move is none:
/// the charges are the relic's now).
pub fn root_row(s: &PathsScratch, act: ActShape, green: Green, charges: u8, out: &mut [u8]) {
    debug_assert_eq!(out.len(), PATH_COLS);
    debug_assert!(s.root_done && s.act == act, "the root not computed");
    out[pa::EXISTS] = 1;
    out[pa::SYMBOL] = 0;
    out[pa::ROW] = 0;
    // One more than a first-row node's.
    out[pa::TO_BOSS] = (act.last + 2) as u8;
    let left = charges.min(MAX_CHARGES) as usize;
    let counts = if left == 0 {
        &s.root
    } else {
        let w = s.wing.as_deref().expect("the records under charges");
        debug_assert!(w.from == 0, "the root not computed under charges");
        &w.root[left - 1]
    };
    put_counts(counts, out);
    out[pa::NEEDS_WING] = 0;
    (out[pa::GREEN_KEY], out[pa::FLIGHTS_TO_BURNING]) = match green {
        Green::All(code) => (code, 0),
        Green::Charges(charges) => {
            debug_assert!(s.flights_done, "flights not computed");
            let f = s.root_flights;
            let code = if f <= charges {
                GREEN_KEY_REACHABLE
            } else {
                GREEN_KEY_UNREACHABLE
            };
            (code, f)
        }
    };
}

/// The `green_key` code of the node at `map` row `r` from the records (computed, the flights too
/// under [`Green::Charges`]): `green`'s shared code, else REACHABLE when the node's fewest flights
/// to the burning elite are at most the charges left after the move to it (one fewer when
/// `needs_wing`), UNREACHABLE otherwise. The one definition [`node_row`] writes and the key
/// forfeit reads ([`current_node`]; `sts::forfeit`).
fn green_code(s: &PathsScratch, r: usize, green: Green, needs_wing: bool) -> u8 {
    match green {
        Green::All(code) => code,
        Green::Charges(charges) => {
            debug_assert!(s.flights_done, "flights not computed");
            let f = s.flights[r];
            // Along drawn edges alone (no flight) the records' own lane says the same.
            debug_assert_eq!(f == 0, s.lanes[r].hi[BURNING] != 0, "map row {r}");
            let left = charges.saturating_sub(needs_wing as u8);
            if f <= left {
                GREEN_KEY_REACHABLE
            } else {
                GREEN_KEY_UNREACHABLE
            }
        }
    }
}

/// What `paths` says of the current node (its row 0) and what the `map` table shows ahead of it,
/// for the key forfeit (`sts::forfeit`, schema 1.25): read from the same records and the same
/// definitions [`write`] writes from, so the forfeit decides on what the network sees. The
/// forfeit reads a node alone: before the act's first map click (where row 0 is the root since
/// schema 1.26) it asks nothing (`EncodeScratch::forfeit_node`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurrentNode {
    /// The current node's `green_key` (row 0's column; [`green_code`]): REACHABLE when the burning
    /// elite's node is reachable from it (itself included) with Wing Boots' charges left,
    /// UNREACHABLE when not (also at the boss), HELD or OFF as every node's.
    pub green: u8,
    /// A REST node strictly after the current one on a drawn path (the drawn-edge record's
    /// `rest_none` is 0; row 0's column says the same under any charges: before Act 4 every node
    /// below the act's last row reaches that row's rest sites, and a flight adds none, the last
    /// row being rests alone and TheEnding's rows single nodes).
    pub rest_ahead: bool,
    /// A TREASURE node strictly after the current one on a drawn path ([`symbol_ahead`]): the
    /// map's chests (row 8 of Acts 1-3 is treasure rooms alone, J:dungeons/AbstractDungeon.java:
    /// 531, and every path crosses it, so a flight adds none); an unvisited `?` shows EVENT
    /// whatever it may roll, so it counts as none.
    pub treasure_ahead: bool,
    /// The most `?` (EVENT) nodes strictly after the current one on one drawn path (the
    /// drawn-edge record's `end_event_max`, less the node's own: an entered `?` that rolled an
    /// event still shows EVENT). Tiny Chest's counter makes the k-th `?` entered from here a
    /// chest (`sts::forfeit`).
    pub events_ahead_max: u8,
    /// The rows after the current one that hold a `?` node: the most a path with Wing Boots'
    /// flights could enter (one node per row), an upper bound for the flights' case.
    pub event_rows_ahead: u8,
}

/// [`CurrentNode`] of the current node at `map` row `current` (a `map` table row of the act
/// `act`, as the encoder wrote it; `green` the decision's [`green_from`]), from `s`'s records
/// (computed here where missing: the encoder's own cache).
pub fn current_node(
    map: &[u8],
    current: usize,
    act: ActShape,
    green: Green,
    s: &mut PathsScratch,
) -> CurrentNode {
    let last = act.last;
    ensure(map, act, 1u128 << current, s);
    if matches!(green, Green::Charges(_)) {
        compute_flights(map, last, s);
    }
    let own = (KIND[map[current * MAP_COLS + mp::SYMBOL] as usize & 15] & K_EVENT != 0) as u8;
    let row = &s.rows[current];
    CurrentNode {
        green: green_code(s, current, green, false),
        rest_ahead: row[o(pa::REST_NONE)] == 0,
        treasure_ahead: symbol_ahead(map, current, last, super::view::ROOM_SYMBOL_TREASURE as u8),
        events_ahead_max: row[o(pa::END_EVENT_MAX)].saturating_sub(own),
        event_rows_ahead: if current == BOSS {
            0
        } else {
            (current / WIDTH + 1..=last)
                .filter(|&y| {
                    (0..WIDTH).any(|x| {
                        map[(y * WIDTH + x) * MAP_COLS + mp::SYMBOL]
                            == super::view::ROOM_SYMBOL_EVENT as u8
                    })
                })
                .count() as u8
        },
    }
}

/// Whether a node of `symbol` lies strictly after the node at `map` row `current` on a drawn path
/// (a forward pass over per-row bitmasks of the nodes its drawn edges reach); none after the boss
/// row.
fn symbol_ahead(map: &[u8], current: usize, last: usize, symbol: u8) -> bool {
    if current == BOSS {
        return false;
    }
    let (cy, cx) = (current / WIDTH, current % WIDTH);
    let mut row = successors(map, cy, cx);
    let mut y = cy + 1;
    while row != 0 && y <= last {
        let mut next = 0u128;
        let mut bits = row;
        while bits != 0 {
            let x = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            if map[(y * WIDTH + x) * MAP_COLS + mp::SYMBOL] == symbol {
                return true;
            }
            next |= successors(map, y, x);
        }
        row = next;
        y += 1;
    }
    false
}

/// How the green key reads at a decision: OFF without the final act, HELD with the emerald key
/// (`scalars` 48 and 50), else by Wing Boots' charges ([`wing_charges`]).
pub fn green_from(final_act: bool, emerald: bool, relics: &[i16]) -> Green {
    green_with(final_act, emerald, wing_charges(relics))
}

/// [`green_from`] with Wing Boots' charges read already.
fn green_with(final_act: bool, emerald: bool, charges: u8) -> Green {
    if !final_act {
        Green::All(GREEN_KEY_OFF)
    } else if emerald {
        Green::All(GREEN_KEY_HELD)
    } else {
        Green::Charges(charges)
    }
}

/// Wing Boots' charges left, from the observation's `relics` row: its counter while above 0 and
/// not used up (module docs, "Wing Boots"), else 0 (also without the relic).
pub fn wing_charges(relics: &[i16]) -> u8 {
    let id = RelicId::WingedGreaves.index() as i16 + 1;
    for row in relics.as_chunks::<RELIC_COLS>().0 {
        if row[rc::RELIC_ID] == 0 {
            break;
        }
        if row[rc::RELIC_ID] == id {
            return if row[rc::USED_UP] == 0 && row[rc::COUNTER] > 0 {
                row[rc::COUNTER].min(u8::MAX as i16) as u8
            } else {
                0
            };
        }
    }
    0
}

/// Whether the move from the current node `current` to map row `r` spends a Wing Boots charge:
/// both grid nodes, `r` on the next row, and no drawn edge between them (the boss click and the
/// first row's are no flights).
fn needs_wing(map: &[u8], current: Option<usize>, r: usize) -> bool {
    let Some(c) = current else {
        return false;
    };
    if c == BOSS || r == BOSS {
        return false;
    }
    let (cy, cx, y, x) = (c / WIDTH, c % WIDTH, r / WIDTH, r % WIDTH);
    debug_assert_eq!(y, cy + 1, "MAP option {r} not on the row after {c}");
    if y != cy + 1 {
        return false;
    }
    // Bit d of the current node's edges is the edge to (cx - 1 + d, cy + 1).
    successors(map, cy, cx) >> x & 1 == 0
}

/// Where the player stands on the act's map: what `paths` row 0 describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Nowhere the `map` table shows (no map): a zero row.
    Nowhere,
    /// Before the act's first map click ([`PublicView::at_map_root`]): the root (schema 1.26).
    ///
    /// [`PublicView::at_map_root`]: super::view::PublicView::at_map_root
    Root,
    /// On the node of this `map` row ([`PublicView::current_map_row`]; the boss row from the
    /// boss click until the next act).
    ///
    /// [`PublicView::current_map_row`]: super::view::PublicView::current_map_row
    Node(usize),
}

/// Writes `obs.paths` (zeroed by the caller) from `obs`'s `map`, `options`, `relics` and
/// `scalars` rows and where the player stands (`at`); returns the MAP options past `paths`' rows
/// (for `scalars.obs_overflow`: none expected, at most 7 nodes per map row with Wing Boots).
pub fn write(obs: &mut ObsRow<'_>, at: Standing, s: &mut PathsScratch) -> i32 {
    // The root's successors: the first row's nodes (a map without any shows no root).
    let first_row = match at {
        Standing::Root => nodes_from(obs.map, 0, 0),
        _ => 0,
    };
    let current = match at {
        Standing::Node(r) => Some(r),
        _ => None,
    };
    let mut want = current.map_or(first_row, |r| 1u128 << r);
    // The lowest row shown (the boss is on none): the records under charges start there.
    let mut from = match current {
        Some(r) if r != BOSS => r / WIDTH,
        None if first_row != 0 => 0,
        _ => NO_ROW,
    };
    let mut overflow = 0;
    for i in 0..OPTION_ROWS {
        let o = &obs.options[i * OPTION_COLS..(i + 1) * OPTION_COLS];
        if o[oc::KIND] as i32 != OPTION_KIND_MAP {
            continue;
        }
        if 1 + i >= PATH_ROWS {
            debug_assert!(false, "MAP option row {i} past the paths table");
            overflow += 1;
            continue;
        }
        let r = o[oc::REF_ROW] as usize;
        want |= 1u128 << r;
        if r != BOSS {
            from = from.min(r / WIDTH);
        }
    }
    if want == 0 {
        return overflow;
    }
    let act = ActShape::of(obs.scalars[sc::ACT]);
    let charges = wing_charges(obs.relics);
    let green = green_with(
        obs.scalars[sc::FINAL_ACT] != 0,
        obs.scalars[sc::EMERALD_KEY] != 0,
        charges,
    );
    ensure(obs.map, act, want, s);
    if matches!(green, Green::Charges(_)) {
        compute_flights(obs.map, act.last, s);
    }
    if first_row != 0 {
        ensure_root(obs.map, act, s);
    }
    if charges > 0 && from != NO_ROW {
        ensure_wing(obs.map, act, from, s);
    }
    if let Some(r) = current {
        node_row(
            obs.map,
            s,
            r,
            act,
            green,
            charges,
            false,
            &mut obs.paths[..PATH_COLS],
        );
    } else if first_row != 0 {
        root_row(s, act, green, charges, &mut obs.paths[..PATH_COLS]);
    }
    for i in 0..OPTION_ROWS.min(PATH_ROWS - 1) {
        let o = &obs.options[i * OPTION_COLS..(i + 1) * OPTION_COLS];
        if o[oc::KIND] as i32 == OPTION_KIND_MAP {
            let r = o[oc::REF_ROW] as usize;
            node_row(
                obs.map,
                s,
                r,
                act,
                green,
                charges,
                needs_wing(obs.map, current, r),
                &mut obs.paths[(1 + i) * PATH_COLS..(2 + i) * PATH_COLS],
            );
        }
    }
    overflow
}

/// [`write`] with the worker thread's records (a search-pool slot's: module docs, "Cost").
pub fn write_per_thread(obs: &mut ObsRow<'_>, at: Standing) -> i32 {
    THREAD_PATHS.with_borrow_mut(|s| write(obs, at, s.get_or_insert_with(Box::default)))
}

/// [`current_node`] with the worker thread's records (a search-pool slot's, as [`write_per_thread`]).
pub fn current_node_per_thread(
    map: &[u8],
    current: usize,
    act: ActShape,
    green: Green,
) -> CurrentNode {
    THREAD_PATHS.with_borrow_mut(|s| {
        current_node(map, current, act, green, s.get_or_insert_with(Box::default))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hand-built map of four rows under Acts 1-3's rule (its rows before the treasure row).
    const FOUR_ROWS: ActShape = ActShape {
        last: 3,
        ending: false,
    };
    use crate::sts::view::{
        ROOM_SYMBOL_ELITE, ROOM_SYMBOL_EVENT, ROOM_SYMBOL_MONSTER, ROOM_SYMBOL_REST,
        ROOM_SYMBOL_SHOP,
    };

    #[test]
    fn same_shape_ignores_dyn_bytes_only() {
        let mut a = [0u8; MAP_BYTES];
        for (i, b) in a.iter_mut().enumerate() {
            *b = (i * 7 % 251) as u8;
        }
        for i in 0..MAP_BYTES {
            let mut b = a;
            b[i] ^= 0x10;
            assert_eq!(same_shape(&a, &b), i % MAP_COLS == mp::DYN, "byte {i}");
        }
    }

    #[test]
    fn successors_follow_the_edge_bits() {
        let mut map = [0u8; MAP_BYTES];
        // (0, 0) with all three edges; (6, 0) likewise: the off-grid edges drop out.
        map[mp::EDGES] = 7;
        map[6 * MAP_COLS + mp::EDGES] = 7;
        assert_eq!(successors(&map, 0, 0), 0b11);
        assert_eq!(successors(&map, 0, 6), 0b110_0000);
        map[mp::EDGES] = 0b010;
        assert_eq!(successors(&map, 0, 0), 0b1);
    }

    #[test]
    fn the_count_columns_keep_their_order_in_a_record() {
        // `Out` is columns 4..=18 then 22..=47, in the table's order: `put_counts` copies two runs.
        let cols: Vec<usize> = (pa::END_MONSTER_MIN..=pa::REST_NONE)
            .chain(pa::NEXT_SHOP_MIN..PATH_COLS)
            .collect();
        assert_eq!(cols.len(), OUT);
        for (i, &c) in cols.iter().enumerate() {
            assert_eq!(o(c), i, "column {c}");
        }
        let counts: Out = std::array::from_fn(|i| i as u8 + 1);
        let mut row = [0u8; PATH_COLS];
        put_counts(&counts, &mut row);
        for (i, &c) in cols.iter().enumerate() {
            assert_eq!(row[c], i as u8 + 1, "column {c}");
        }
        for c in [
            pa::EXISTS,
            pa::SYMBOL,
            pa::ROW,
            pa::TO_BOSS,
            pa::GREEN_KEY,
            pa::NEEDS_WING,
            pa::FLIGHTS_TO_BURNING,
        ] {
            assert_eq!(row[c], 0, "column {c}");
        }
    }

    /// The route spec's worked example (docs/research/2026-11-11-map-route-spec.md §2.1): one
    /// start A (MONSTER) on row 1; B (`?`) and C (ELITE) on row 2; D (REST) and F (MONSTER) on
    /// row 3; G (SHOP) on row 4, which enters the boss. Edges A-B, A-C, B-D, C-D, C-F, D-G, F-G:
    /// the paths from A are A-B-D-G, A-C-D-G and A-C-F-G.
    fn worked_example() -> ([u8; MAP_BYTES], [usize; 6]) {
        let mut map = [0u8; MAP_BYTES];
        let mut node = |x: usize, y: usize, sym: i32, to: &[usize]| {
            let r = y * WIDTH + x;
            map[r * MAP_COLS + mp::SYMBOL] = sym as u8;
            for &nx in to {
                map[r * MAP_COLS + mp::EDGES] |= 1 << (nx + 1 - x);
            }
            r
        };
        let a = node(2, 0, ROOM_SYMBOL_MONSTER, &[1, 2]);
        let b = node(1, 1, ROOM_SYMBOL_EVENT, &[2]);
        let c = node(2, 1, ROOM_SYMBOL_ELITE, &[2, 3]);
        let d = node(2, 2, ROOM_SYMBOL_REST, &[2]);
        let f = node(3, 2, ROOM_SYMBOL_MONSTER, &[2]);
        // The last row's node enters the boss: no drawn edge.
        let g = node(2, 3, ROOM_SYMBOL_SHOP, &[]);
        (map, [a, b, c, d, f, g])
    }

    fn row_of(
        map: &[u8],
        s: &PathsScratch,
        r: usize,
        act: ActShape,
        charges: u8,
    ) -> [u8; PATH_COLS] {
        let mut out = [0u8; PATH_COLS];
        node_row(
            map,
            s,
            r,
            act,
            Green::All(GREEN_KEY_OFF),
            charges,
            false,
            &mut out,
        );
        out
    }

    #[test]
    fn the_specs_worked_example() {
        let (map, [a, b, c, d, f, g]) = worked_example();
        let act = FOUR_ROWS;
        let mut s = PathsScratch::default();
        compute(&map, act, &mut s);
        let at_a = row_of(&map, &s, a, act, 0);
        // The spec's table, column by column.
        for (col, want, name) in [
            (pa::NEXT_SHOP_MIN, 3, "next_shop_min"),
            (pa::NEXT_SHOP_MAX, 3, "next_shop_max"),
            (pa::NEXT_REST_MIN, 2, "next_rest_min"),
            (pa::NEXT_REST_MAX, 0, "next_rest_max"),
            (pa::NEXT_ELITE_MIN, 1, "next_elite_min"),
            (pa::NEXT_ELITE_MAX, 0, "next_elite_max"),
            (pa::SHOP_FIGHTS_MIN, 1, "shop_fights_min"),
            (pa::SHOP_FIGHTS_MAX, 3, "shop_fights_max"),
            (pa::CAMPFIRE_FIGHTS_MIN, 1, "campfire_fights_min"),
            (pa::CAMPFIRE_FIGHTS_MAX, 2, "campfire_fights_max"),
            (pa::REST_MONSTER_MIN, 1, "rest_monster_min"),
            (pa::REST_MONSTER_MAX, 1, "rest_monster_max"),
            (pa::REST_ELITE_MIN, 0, "rest_elite_min"),
            (pa::REST_ELITE_MAX, 1, "rest_elite_max"),
            (pa::ELITE1_REST_MAX, 1, "elite1_rest_max"),
            (pa::ELITE1_MONSTER_MIN, 1, "elite1_monster_min"),
            (pa::ELITE2_REST_MAX, 0, "elite2_rest_max"),
            (pa::ELITE2_MONSTER_MIN, 0, "elite2_monster_min"),
            (pa::END_ELITE_MAX, 1, "end_elite_max"),
            (pa::RESTED_ELITE_MAX, 0, "rested_elite_max"),
        ] {
            assert_eq!(at_a[col], want, "{name} at A");
        }
        // The whole row at A (the columns the spec's table leaves out by hand: the `?` B is the
        // one EVENT, one move away, on one path of three; the 4-row map is all "early").
        #[rustfmt::skip]
        let want_a = [
            1, ROOM_SYMBOL_MONSTER as u8, 1, 4,
            // end: monster 1-2, elite 0-1, rest 0-1, shop 1-1, event 0-1
            1, 2, 0, 1, 0, 1, 1, 1, 0, 1,
            // rest_monster 1-1, rest_elite 0-1, rest_none, green_key, needs_wing, flights
            1, 1, 0, 1, 0, 0, 0, 0,
            // next min: shop, rest, elite, event; next max: elite, rest, shop
            3, 2, 1, 1, 0, 0, 3,
            // shop_fights, campfire_fights
            1, 3, 1, 2,
            // early elite, early rest, late elite, late rest
            0, 1, 0, 1, 0, 0, 0, 0,
            // elite k rest max, elite k monster min, rested
            1, 0, 0, 1, 0, 0, 0,
        ];
        assert_eq!(at_a, want_a);
        // C (the elite): D and F follow; its paths C-D-G and C-F-G.
        #[rustfmt::skip]
        let want_c = [
            1, ROOM_SYMBOL_ELITE as u8, 2, 3,
            0, 1, 1, 1, 0, 1, 1, 1, 0, 0,
            0, 0, 1, 1, 0, 0, 0, 0,
            2, 1, 0, 0, 0, 0, 2,
            1, 2, 1, 1,
            1, 1, 0, 1, 0, 0, 0, 0,
            1, 0, 0, 0, 0, 0, 0,
        ];
        assert_eq!(row_of(&map, &s, c, act, 0), want_c);
        // G (the shop on the last row): nothing after it but the boss.
        let at_g = row_of(&map, &s, g, act, 0);
        assert_eq!(&at_g[..4], [1, ROOM_SYMBOL_SHOP as u8, 4, 1]);
        assert_eq!((at_g[pa::END_SHOP_MIN], at_g[pa::END_SHOP_MAX]), (1, 1));
        assert_eq!(at_g[pa::REST_NONE], 1);
        assert!(
            at_g[pa::NEXT_SHOP_MIN..].iter().all(|&v| v == 0),
            "{at_g:?}"
        );
        // The root: one start, so A's paths, one move further, A no longer "the node".
        let mut root = [0u8; PATH_COLS];
        root_row(&s, act, Green::All(GREEN_KEY_OFF), 0, &mut root);
        #[rustfmt::skip]
        let want_root = [
            1, 0, 0, 5,
            1, 2, 0, 1, 0, 1, 1, 1, 0, 1,
            1, 1, 0, 1, 0, 0, 0, 0,
            4, 3, 2, 2, 0, 0, 4,
            1, 3, 1, 2,
            0, 1, 0, 1, 0, 0, 0, 0,
            1, 0, 0, 1, 0, 0, 0,
        ];
        assert_eq!(root, want_root);
        // Wing Boots. The map's one flight: from B to F, the other node of row 3 (A's and C's
        // edges reach every node of their next rows; D and F have G alone above them). So with a
        // charge B's paths are B-D-G and B-F-G: a monster, no rest and a fight before the shop
        // become possible, and a rest is no longer certain.
        let at_b = row_of(&map, &s, b, act, 0);
        #[rustfmt::skip]
        let want_b = [
            1, ROOM_SYMBOL_EVENT as u8, 2, 3,
            0, 0, 0, 0, 1, 1, 1, 1, 1, 1,
            0, 0, 0, 0, 0, 0, 0, 0,
            2, 1, 0, 0, 0, 1, 2,
            0, 0, 0, 0,
            0, 0, 1, 1, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0,
        ];
        assert_eq!(at_b, want_b);
        #[rustfmt::skip]
        let want_b_charged = [
            1, ROOM_SYMBOL_EVENT as u8, 2, 3,
            0, 1, 0, 0, 0, 1, 1, 1, 1, 1,
            0, 0, 0, 0, 0, 0, 0, 0,
            2, 1, 0, 0, 0, 0, 2,
            0, 1, 0, 0,
            0, 0, 0, 1, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0,
        ];
        for charges in 1..=3 {
            assert_eq!(
                row_of(&map, &s, b, act, charges),
                want_b_charged,
                "{charges} charges"
            );
        }
        // Every other node, and the root, keeps its counts under any charges: D, F and G have no
        // other node to fly to, C's edges reach both nodes above it, and A's one more path,
        // A-B-F-G (two monsters, no elite, no rest, two fights before the shop), is inside every
        // minimum and maximum of its drawn paths.
        for charges in 1..=3 {
            for r in [a, c, d, f, g] {
                assert_eq!(
                    row_of(&map, &s, r, act, charges),
                    row_of(&map, &s, r, act, 0),
                    "map row {r}, {charges} charges"
                );
            }
            let mut charged_root = [0u8; PATH_COLS];
            root_row(
                &s,
                act,
                Green::All(GREEN_KEY_OFF),
                charges,
                &mut charged_root,
            );
            assert_eq!(charged_root, want_root, "the root, {charges} charges");
        }
        // A MAP option's row reads the charges after its move: with one charge and a flight, the
        // drawn-edge record; with two, the record at one.
        let mut winged = [0u8; PATH_COLS];
        node_row(
            &map,
            &s,
            b,
            act,
            Green::All(GREEN_KEY_OFF),
            1,
            true,
            &mut winged,
        );
        let mut plain = at_b;
        plain[pa::NEEDS_WING] = 1;
        assert_eq!(winged, plain);
        node_row(
            &map,
            &s,
            b,
            act,
            Green::All(GREEN_KEY_OFF),
            2,
            true,
            &mut winged,
        );
        let mut charged = want_b_charged;
        charged[pa::NEEDS_WING] = 1;
        assert_eq!(winged, charged);
    }

    #[test]
    fn a_rest_followed_by_an_elite_counts_as_rested() {
        // REST (row 1) -> ELITE (row 2) -> REST (row 3) -> ELITE (row 4, the last row), one lane;
        // beside row 2's elite a MONSTER, joined to the same rest above and below.
        let mut map = [0u8; MAP_BYTES];
        let mut node = |x: usize, y: usize, sym: i32, to: &[usize]| {
            let r = y * WIDTH + x;
            map[r * MAP_COLS + mp::SYMBOL] = sym as u8;
            for &nx in to {
                map[r * MAP_COLS + mp::EDGES] |= 1 << (nx + 1 - x);
            }
            r
        };
        let r1 = node(1, 0, ROOM_SYMBOL_REST, &[1, 2]);
        let e2 = node(1, 1, ROOM_SYMBOL_ELITE, &[1]);
        let m2 = node(2, 1, ROOM_SYMBOL_MONSTER, &[1]);
        let r3 = node(1, 2, ROOM_SYMBOL_REST, &[1]);
        let e4 = node(1, 3, ROOM_SYMBOL_ELITE, &[]);
        let act = FOUR_ROWS;
        let mut s = PathsScratch::default();
        compute(&map, act, &mut s);
        let rested = |r: usize| row_of(&map, &s, r, act, 0)[pa::RESTED_ELITE_MAX];
        // From the first rest: its elite and the last one, both right after a rest.
        assert_eq!(rested(r1), 2);
        // An elite at the node itself never counts; the one after the next rest does.
        assert_eq!(
            (rested(e2), rested(m2), rested(r3), rested(e4)),
            (1, 1, 1, 0)
        );
        // The joint columns: the paths with two elites are R-E-R-E alone (two rests, no monster).
        let at = row_of(&map, &s, r1, act, 0);
        assert_eq!((at[pa::ELITE1_REST_MAX], at[pa::ELITE2_REST_MAX]), (2, 2));
        assert_eq!(
            (at[pa::ELITE1_MONSTER_MIN], at[pa::ELITE2_MONSTER_MIN]),
            (0, 0)
        );
        assert_eq!(
            (at[pa::ELITE3_REST_MAX], at[pa::ELITE3_MONSTER_MIN]),
            (0, 0)
        );
        assert_eq!((at[pa::END_ELITE_MIN], at[pa::END_ELITE_MAX]), (1, 2));
        // Every path meets an elite after the first rest, within three moves (the next move at
        // best: the last row's on the path through the monster), and a rest in exactly two.
        assert_eq!((at[pa::NEXT_ELITE_MIN], at[pa::NEXT_ELITE_MAX]), (1, 3));
        assert_eq!((at[pa::NEXT_REST_MIN], at[pa::NEXT_REST_MAX]), (2, 2));
        // The root reads the first rest as a node after it: one move further, no elite rested
        // more.
        let mut root = [0u8; PATH_COLS];
        root_row(&s, act, Green::All(GREEN_KEY_OFF), 0, &mut root);
        assert_eq!(
            (root[pa::ROW], root[pa::TO_BOSS], root[pa::RESTED_ELITE_MAX]),
            (0, 5, 2)
        );
        assert_eq!((root[pa::NEXT_REST_MIN], root[pa::NEXT_REST_MAX]), (1, 1));
        assert_eq!((root[pa::END_REST_MIN], root[pa::END_REST_MAX]), (2, 2));
    }

    #[test]
    fn the_ending_is_the_acts_own_bit_not_its_row_count() {
        // The shapes the encoder gives the pass: TheEnding from `scalars.act` 4 alone.
        let plain = ActShape {
            last: 14,
            ending: false,
        };
        assert_eq!(
            [1, 2, 3, 0].map(ActShape::of),
            [plain; 4],
            "Acts 1-3 (and no act)"
        );
        let the_ending = ActShape {
            last: THE_ENDING_LAST_ROW,
            ending: true,
        };
        assert_eq!(ActShape::of(4), the_ending);
        // A hand-built map with as many rows as TheEnding's (REST, ELITE, REST in one lane, the
        // last row entering the boss) under Acts 1-3's rule: its rows lie before the treasure
        // row, so its elite and rests are "early". The same rows as TheEnding's are "late".
        let mut map = [0u8; MAP_BYTES];
        for (y, sym) in [ROOM_SYMBOL_REST, ROOM_SYMBOL_ELITE, ROOM_SYMBOL_REST]
            .into_iter()
            .enumerate()
        {
            let r = y * WIDTH + 3;
            map[r * MAP_COLS + mp::SYMBOL] = sym as u8;
            // The edge straight up, but on the last row.
            map[r * MAP_COLS + mp::EDGES] = if y < 2 { 0b010 } else { 0 };
        }
        let three_rows = ActShape {
            last: 2,
            ending: false,
        };
        let (first, early, late) = (3, pa::EARLY_ELITE_MIN, pa::LATE_ELITE_MIN);
        let mut s = PathsScratch::default();
        // One scratch through the three: the shape is part of the records' key, so the same
        // rows under the other shape are computed again, never served from the other's records.
        let mut rows = Vec::new();
        for act in [three_rows, the_ending, three_rows] {
            let before = s.computed;
            compute(&map, act, &mut s);
            assert!(s.computed > before, "{act:?}: served from another shape");
            let at = row_of(&map, &s, first, act, 0);
            let mut root = [0u8; PATH_COLS];
            root_row(&s, act, Green::All(GREEN_KEY_OFF), 0, &mut root);
            // One elite and two rests on the one path, on whichever side the act puts them.
            let (here, there) = if act.ending {
                (late, early)
            } else {
                (early, late)
            };
            for row in [&at, &root] {
                assert_eq!(row[here..here + 4], [1, 1, 2, 2], "{act:?}");
                assert_eq!(row[there..there + 4], [0; 4], "{act:?}");
                assert_eq!((row[pa::END_ELITE_MAX], row[pa::END_REST_MAX]), (1, 2));
            }
            rows.push((at, root));
        }
        // The shapes differ in those eight columns and nothing else (a node's; the root's).
        assert_eq!(rows[0], rows[2]);
        for col in 0..PATH_COLS {
            let moved = (early..late + 4).contains(&col);
            assert_eq!(rows[0].0[col] != rows[1].0[col], moved, "column {col}");
            assert_eq!(
                rows[0].1[col] != rows[1].1[col],
                moved,
                "column {col}, the root"
            );
        }
        // The same call again is served from the records.
        let before = s.computed;
        compute(&map, three_rows, &mut s);
        assert_eq!(s.computed, before);
    }
}
