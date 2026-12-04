//! Java: com/megacrit/cardcrawl/map/ — the act's map: `MapRoomNode` and `MapEdge` as data (the
//! node's logic methods; its `update()` is the map screen's click handling, track B), the
//! generator ([`map_generator`], `MapGenerator.java`) and the room-type assigner
//! ([`room_type_assigner`], `RoomTypeAssigner.java`), and `DungeonMap`'s one logic fact: the boss
//! node `new MapRoomNode(-1, 15)` (J:map/DungeonMap.java:75).
//!
//! Java's `AbstractDungeon.map` is an `ArrayList<ArrayList<MapRoomNode>>` indexed `[y][x]`
//! (J:dungeons/AbstractDungeon.java:82); [`DungeonMap`] holds the same grid. A node's `room` is
//! the room object the generator gave it (`null` for a node on no path, except on the rows
//! `assignRowAsRoomType` fills whole); here it is the room's class, and the room object is
//! built when the node is entered (`nextRoomTransition`, track B). Nodes are addressed by
//! `(x, y)` everywhere: Java compares nodes by identity, and every node of the grid is unique
//! by its coordinates.
//!
//! The engine's own additions (not Java; `notes/archive/m3.review.md` item 1, the node rule):
//! [`DungeonMap::find_room`], [`DungeonMap::start_node`] and [`DungeonMap::path_to`].

pub mod map_generator;
pub mod room_type_assigner;

use crate::rooms::RoomClass;
use std::sync::Arc;

/// `MapGenerator.generateDungeon(15, 7, 6, mapRng)`'s arguments (J:dungeons/AbstractDungeon.java:
/// 510-512): the map's rows, columns and path count.
pub const MAP_HEIGHT: i32 = 15;
pub const MAP_WIDTH: i32 = 7;
pub const MAP_PATH_DENSITY: i32 = 6;

/// The boss node `new MapRoomNode(-1, 15)` of `DungeonMap.update` (J:map/DungeonMap.java:75):
/// where the act's boss room is entered from row 14.
pub const BOSS_NODE: (i32, i32) = (-1, 15);

/// What the boss click pushes onto the path when nothing was pushed before (J:map/DungeonMap.
/// java:81-83): `(1, 15)`.
pub const BOSS_PATH_ENTRY: (i32, i32) = (1, 15);

/// `MapEdge` (J:map/MapEdge.java): the four coordinates and `taken`. The dot positions, colours
/// and the `MathUtils.random()` of the 9-argument constructor are display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapEdge {
    pub src_x: i32,
    pub src_y: i32,
    pub dst_x: i32,
    pub dst_y: i32,
    /// `taken` (:22): `markAsTaken()` sets it when the edge is walked.
    pub taken: bool,
}

impl MapEdge {
    pub fn new(src_x: i32, src_y: i32, dst_x: i32, dst_y: i32) -> MapEdge {
        MapEdge {
            src_x,
            src_y,
            dst_x,
            dst_y,
            taken: false,
        }
    }

    /// `compareTo(e)` (:72-93): by `dstX`, then `dstY`; `EdgeComparator` (J:map/EdgeComparator.java)
    /// is this comparison.
    pub fn compare_to(&self, e: &MapEdge) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        if self.dst_x > e.dst_x {
            return Ordering::Greater;
        }
        if self.dst_x < e.dst_x {
            return Ordering::Less;
        }
        if self.dst_y > e.dst_y {
            return Ordering::Greater;
        }
        if self.dst_y < e.dst_y {
            return Ordering::Less;
        }
        Ordering::Equal
    }

    /// `markAsTaken()` (:95-98): `taken = true`; the colour is display.
    pub fn mark_as_taken(&mut self) {
        self.taken = true;
    }
}

/// `MapRoomNode` (J:map/MapRoomNode.java): the logic fields. `offsetX/Y`, `oscillateTimer`,
/// `angle` (four `MathUtils.random` draws per constructor), the hitbox, colours, scale and the
/// flame effects are display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapRoomNode {
    pub x: i32,
    pub y: i32,
    /// `room` (:53): the class of the room object the generator assigned, `None` for `null`.
    pub room: Option<RoomClass>,
    /// `edges` (:54), kept in the order Java keeps them (`addEdge` appends, the generator sorts).
    edges: Vec<MapEdge>,
    /// `parents` (:46): the nodes whose paths reached this one, as `(x, y)`, in `addParent`
    /// order (duplicates included, as in Java).
    parents: Vec<(i32, i32)>,
    /// `taken` (:55).
    pub taken: bool,
    /// `hasEmeraldKey` (:58): `setEmeraldElite` sets it only with the final act available
    /// (J:dungeons/AbstractDungeon.java:541-558); the pinned profile keeps it off.
    pub has_emerald_key: bool,
}

impl MapRoomNode {
    /// `new MapRoomNode(x, y)` (:62-67).
    pub fn new(x: i32, y: i32) -> MapRoomNode {
        MapRoomNode {
            x,
            y,
            room: None,
            edges: Vec::new(),
            parents: Vec::new(),
            taken: false,
            has_emerald_key: false,
        }
    }

    /// `hasEdges()` (:69-71).
    pub fn has_edges(&self) -> bool {
        !self.edges.is_empty()
    }

    /// `addEdge(e)` (:73-84): appended unless an equal edge (`compareTo == 0`) is there.
    pub fn add_edge(&mut self, e: MapEdge) {
        let mut unique = true;
        for other in &self.edges {
            if e.compare_to(other) == std::cmp::Ordering::Equal {
                unique = false;
            }
        }
        if unique {
            self.edges.push(e);
        }
    }

    /// `delEdge(e)` (:86-88): `ArrayList.remove(Object)`, the first edge equal to `e` (MapEdge
    /// has no `equals`, so Java removes that object; a node's edges are unique by `compareTo`,
    /// so the first edge with `e`'s coordinates is that object).
    pub fn del_edge(&mut self, e: &MapEdge) {
        if let Some(i) = self.edges.iter().position(|x| x == e) {
            self.edges.remove(i);
        }
    }

    /// `getEdges()` (:90-92).
    pub fn edges(&self) -> &[MapEdge] {
        &self.edges
    }

    pub fn edges_mut(&mut self) -> &mut Vec<MapEdge> {
        &mut self.edges
    }

    /// `isConnectedTo(node)` (:94-102): an edge to `(x, y)`.
    pub fn is_connected_to(&self, x: i32, y: i32) -> bool {
        self.edges.iter().any(|e| x == e.dst_x && y == e.dst_y)
    }

    /// `getEdgeConnectedTo(node)` (:116-124).
    pub fn edge_connected_to(&mut self, x: i32, y: i32) -> Option<&mut MapEdge> {
        self.edges.iter_mut().find(|e| x == e.dst_x && y == e.dst_y)
    }

    /// `leftNodeAvailable()` (:130-137), `centerNodeAvailable()` (:139-146),
    /// `rightNodeAvailable()` (:148-155).
    pub fn left_node_available(&self) -> bool {
        self.edges.iter().any(|e| e.dst_x < self.x)
    }

    pub fn center_node_available(&self) -> bool {
        self.edges.iter().any(|e| e.dst_x == self.x)
    }

    pub fn right_node_available(&self) -> bool {
        self.edges.iter().any(|e| e.dst_x > self.x)
    }

    /// `addParent(parent)` (:157-159).
    pub fn add_parent(&mut self, parent: (i32, i32)) {
        self.parents.push(parent);
    }

    /// `getParents()` (:161-163).
    pub fn parents(&self) -> &[(i32, i32)] {
        &self.parents
    }
}

/// `AbstractDungeon.map`: the grid of nodes, `[y][x]`.
///
/// The grid is shared copy-on-write (`Arc`; every mutation goes through [`DungeonMap::row_mut`]
/// or [`DungeonMap::node_mut`], which copy it first when it is shared): a game's clone (the
/// search pool's copy of a slot, one per leaf) shares its parent's map, which nothing in a
/// fight changes, instead of copying the 105 nodes and their edge and parent lists (about
/// 9 KB in 130 heap blocks; `env/pool-speed`'s `runs/pool-log.md`). Values are unchanged:
/// equality and `Debug` compare and print the grid.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DungeonMap {
    rows: Arc<Vec<Vec<MapRoomNode>>>,
    /// `DungeonMap.atBoss` (J:map/DungeonMap.java:38): set by `AbstractDungeon.getBoss()`
    /// (J:dungeons/AbstractDungeon.java:2131) when the boss room is built; read by the map's
    /// rendering and the canonical dump (format 2, `ui.map.at_boss`).
    pub at_boss: bool,
}

impl DungeonMap {
    /// No map yet (before the act's constructor; a combat scenario never builds one).
    pub fn empty() -> DungeonMap {
        DungeonMap {
            rows: Arc::new(Vec::new()),
            at_boss: false,
        }
    }

    /// `MapGenerator.createNodes(height, width)` (J:map/MapGenerator.java:55-67): every node of
    /// the grid, no edges.
    pub fn with_nodes(height: i32, width: i32) -> DungeonMap {
        let mut rows = Vec::with_capacity(height as usize);
        for y in 0..height {
            let mut row = Vec::with_capacity(width as usize);
            for x in 0..width {
                row.push(MapRoomNode::new(x, y));
            }
            rows.push(row);
        }
        DungeonMap {
            rows: Arc::new(rows),
            at_boss: false,
        }
    }

    /// `map.size()`: the rows.
    pub fn height(&self) -> i32 {
        self.rows.len() as i32
    }

    /// `map.get(0).size()`: the columns (0 for an empty map).
    pub fn width(&self) -> i32 {
        self.rows.first().map_or(0, |r| r.len() as i32)
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// `map.get(y)`.
    pub fn row(&self, y: i32) -> &[MapRoomNode] {
        &self.rows[y as usize]
    }

    /// `map.get(y)`, to change (the grid is copied first when another game shares it).
    pub fn row_mut(&mut self, y: i32) -> &mut [MapRoomNode] {
        &mut Arc::make_mut(&mut self.rows)[y as usize]
    }

    pub fn rows(&self) -> &[Vec<MapRoomNode>] {
        &self.rows
    }

    /// The shared grid itself, for its identity and weak references (not Java): the env's
    /// encoder caches a grid's `map` table rows under a `Weak` of it, per worker thread for the
    /// search pool's slots and per env for the ring's
    /// (`sts_env::sts::view::MapCache`, `EnvMap`; under a weak reference `Arc::make_mut` moves the grid to
    /// a new allocation instead of changing it in place, so the cached grid's nodes never change
    /// and no deep copy is made). Changes still go through [`DungeonMap::row_mut`] and
    /// [`DungeonMap::node_mut`] alone.
    pub fn grid(&self) -> &Arc<Vec<Vec<MapRoomNode>>> {
        &self.rows
    }

    /// `map.get(y).get(x)` (`MapGenerator.getNode`, J:map/MapGenerator.java:265-267).
    pub fn node(&self, x: i32, y: i32) -> &MapRoomNode {
        &self.rows[y as usize][x as usize]
    }

    /// `map.get(y).get(x)`, to change (the grid is copied first when another game shares it).
    pub fn node_mut(&mut self, x: i32, y: i32) -> &mut MapRoomNode {
        &mut Arc::make_mut(&mut self.rows)[y as usize][x as usize]
    }

    /// The node at `(x, y)` if it is on the grid (the boss node `(-1, 15)` is not).
    pub fn get(&self, x: i32, y: i32) -> Option<&MapRoomNode> {
        if y < 0 || y >= self.height() || x < 0 || x >= self.width() {
            return None;
        }
        Some(self.node(x, y))
    }

    /// Not Java (the node rule, `notes/archive/m3.review.md` item 1): the first node of row `row`
    /// (x ascending) whose room class is `class`, or `None`. A node without edges is on no path
    /// and is never offered, so it does not count even where `assignRowAsRoomType` gave it a
    /// room.
    pub fn find_room(&self, row: i32, class: RoomClass) -> Option<(i32, i32)> {
        if row < 0 || row >= self.height() {
            return None;
        }
        self.row(row)
            .iter()
            .find(|n| n.has_edges() && n.room == Some(class))
            .map(|n| (n.x, n.y))
    }

    /// Not Java (the node rule): the map node an act episode starts a floor-`floor` room of
    /// class `class` in. A boss room is the boss node ([`BOSS_NODE`]). Otherwise the first
    /// matching node on row `floor - 1`; if that row has none, the nearest row with one, the
    /// lower row first (`floor - 1 - d`, then `floor - 1 + d`, for `d = 1, 2, …`); `None` when
    /// the map has no node of that class at all (the caller falls back to a monster room).
    pub fn start_node(&self, floor: i32, class: RoomClass) -> Option<(i32, i32)> {
        if class == RoomClass::MonsterRoomBoss {
            return Some(BOSS_NODE);
        }
        let row = floor - 1;
        if let Some(n) = self.find_room(row, class) {
            return Some(n);
        }
        for d in 1..=self.height() {
            if let Some(n) = self.find_room(row - d, class) {
                return Some(n);
            }
            if let Some(n) = self.find_room(row + d, class) {
                return Some(n);
            }
        }
        None
    }

    /// Not Java (the node rule): the nodes of one path from row 0 to `(x, y)`, `(x, y)` last,
    /// found by a fixed depth-first walk: row-0 nodes with edges in x order, each node's edges
    /// in their stored (sorted) order. Every node with edges lies on a path from row 0 (the
    /// generator only adds edges along such paths), so a node with edges always has one; the
    /// boss node's path is a row-14 node's path plus the boss node. Empty for a node on no path.
    pub fn path_to(&self, x: i32, y: i32) -> Vec<(i32, i32)> {
        let mut path = Vec::new();
        if (x, y) == BOSS_NODE {
            // The boss is reached from any row-14 node (DungeonMap.update: currMapNode.y == 14).
            let last = self.height() - 1;
            if last < 0 {
                return path;
            }
            let Some(n) = self.row(last).iter().find(|n| n.has_edges()) else {
                return path;
            };
            path = self.path_to(n.x, n.y);
            if !path.is_empty() {
                path.push(BOSS_NODE);
            }
            return path;
        }
        if self.get(x, y).is_none() {
            return path;
        }
        for start in self.row(0) {
            if !start.has_edges() {
                continue;
            }
            path.push((start.x, start.y));
            if self.dfs(start.x, start.y, x, y, &mut path) {
                return path;
            }
            path.pop();
        }
        path
    }

    fn dfs(&self, cx: i32, cy: i32, x: i32, y: i32, path: &mut Vec<(i32, i32)>) -> bool {
        if (cx, cy) == (x, y) {
            return true;
        }
        if cy >= y {
            return false;
        }
        for e in self.node(cx, cy).edges() {
            if self.get(e.dst_x, e.dst_y).is_none() {
                continue;
            }
            path.push((e.dst_x, e.dst_y));
            if self.dfs(e.dst_x, e.dst_y, x, y, path) {
                return true;
            }
            path.pop();
        }
        false
    }
}

/// `wingedIsConnectedTo(node)` (J:map/MapRoomNode.java:104-116) for the node on row `ny` from
/// `(x, y)`: any edge whose destination row is the node's, while the player holds Wing Boots
/// (`WingedGreaves`) with `counter > 0`. The "Flight" mod is off (`ModHelper.setModsFalse`). The
/// map screen's click and legality (`screens::dungeon_map_screen`, track B) read it.
pub fn winged_is_connected_to(g: &crate::game::Game, x: i32, y: i32, ny: i32) -> bool {
    let Some(node) = g.map.get(x, y) else {
        return false;
    };
    for e in node.edges() {
        // `ModHelper.isModEnabled("Flight")`: false.
        if ny == e.dst_y
            && crate::characters::abstract_player::get_relic(
                g,
                crate::generated::ids::RelicId::WingedGreaves,
            )
            .is_some_and(|i| g.player.relics[i].counter > 0)
        {
            return true;
        }
    }
    false
}

/// `AbstractDungeon.getCurrMapNode().hasEmeraldKey`: the current node's flag. The boss nodes
/// `(-1, 15)` are fresh `MapRoomNode`s outside the grid, whose flag is never set (so is Act 4's
/// true victory node `(3, 4)`, and its twin on TheEnding's map has none either); every other
/// current node is the map's own object at its coordinates (`setCurrMapNode(nextRoom)` of a
/// clicked node).
pub fn curr_node_has_emerald_key(g: &crate::game::Game) -> bool {
    let (x, y) = g.curr_map_node;
    g.map.get(x, y).is_some_and(|n| n.has_emerald_key)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:map/MapGenerator.java, RoomTypeAssigner.java, MapRoomNode.java): the shape
    //! of a generated map. The jar golden (`tests/it/dungeon.rs`) pins the nodes themselves.

    use super::*;
    use crate::game::Game;

    fn map(seed: i64, asc: i32) -> DungeonMap {
        let g = Game::new_run(seed, asc, None);
        assert_eq!(g.error, None);
        g.map
    }

    /// 15 × 7 nodes; every edge goes one row up within the width, except row 14's boss edges to
    /// `(3, 16)`; a node's edges are sorted and unique; row 0 has no two edges to one node
    /// (`filterRedundantEdgesFromRow`); every node with edges has a room, and so does every node
    /// of rows 0 (monster), 8 (treasure) and 14 (rest) (`assignRowAsRoomType`); a node with
    /// edges above row 0 has a parent with an edge to it.
    #[test]
    fn generated_maps_are_well_formed() {
        for seed in 1..=60 {
            let m = map(seed, (seed % 2) as i32 * 20);
            assert_eq!((m.height(), m.width()), (MAP_HEIGHT, MAP_WIDTH));
            let mut row0_dsts: Vec<(i32, i32)> = Vec::new();
            for row in m.rows() {
                for n in row {
                    for (i, e) in n.edges().iter().enumerate() {
                        assert_eq!((e.src_x, e.src_y), (n.x, n.y));
                        if n.y == MAP_HEIGHT - 1 {
                            assert_eq!((e.dst_x, e.dst_y), (3, 16), "seed {seed}");
                        } else {
                            assert_eq!(e.dst_y, n.y + 1, "seed {seed}");
                            assert!((0..MAP_WIDTH).contains(&e.dst_x));
                            assert!((e.dst_x - n.x).abs() <= 1, "seed {seed} ({},{})", n.x, n.y);
                            assert!(
                                m.node(e.dst_x, e.dst_y).parents().contains(&(n.x, n.y)),
                                "seed {seed}: ({},{}) -> ({},{})",
                                n.x,
                                n.y,
                                e.dst_x,
                                e.dst_y
                            );
                        }
                        if i > 0 {
                            assert_eq!(
                                n.edges()[i - 1].compare_to(e),
                                std::cmp::Ordering::Less,
                                "seed {seed}"
                            );
                        }
                        if n.y == 0 {
                            assert!(!row0_dsts.contains(&(e.dst_x, e.dst_y)), "seed {seed}");
                            row0_dsts.push((e.dst_x, e.dst_y));
                        }
                    }
                    if n.has_edges() {
                        assert!(n.room.is_some(), "seed {seed} ({},{})", n.x, n.y);
                        if n.y > 0 {
                            assert!(
                                n.parents()
                                    .iter()
                                    .any(|&(px, py)| m.node(px, py).is_connected_to(n.x, n.y)),
                                "seed {seed} ({},{})",
                                n.x,
                                n.y
                            );
                        }
                    }
                    match n.y {
                        0 => assert_eq!(n.room, Some(RoomClass::MonsterRoom)),
                        8 => assert_eq!(n.room, Some(RoomClass::TreasureRoom)),
                        14 => assert_eq!(n.room, Some(RoomClass::RestRoom)),
                        _ => {
                            if !n.has_edges() {
                                assert_eq!(n.room, None);
                            }
                        }
                    }
                    // ruleAssignableToRow: no rest or elite room on rows 1-4, no rest room on 13.
                    if (1..=4).contains(&n.y) {
                        assert!(
                            !matches!(
                                n.room,
                                Some(RoomClass::RestRoom | RoomClass::MonsterRoomElite)
                            ),
                            "seed {seed} ({},{}) {:?}",
                            n.x,
                            n.y,
                            n.room
                        );
                    }
                    if n.y == 13 {
                        assert_ne!(n.room, Some(RoomClass::RestRoom), "seed {seed}");
                    }
                }
            }
            // Row 14 has at least one node with edges (every path reaches the top).
            assert!(m.row(14).iter().any(|n| n.has_edges()));
            // Paths: six starts, at least two distinct row-0 nodes (the second is rerolled).
            assert!(m.row(0).iter().filter(|n| n.has_edges()).count() >= 2);
        }
    }

    /// `MapEdge.compareTo` and `addEdge`'s uniqueness.
    #[test]
    fn edges_compare_by_destination_and_dedup() {
        use std::cmp::Ordering;
        let a = MapEdge::new(0, 0, 1, 1);
        let b = MapEdge::new(5, 0, 1, 1);
        let c = MapEdge::new(0, 0, 2, 1);
        let d = MapEdge::new(0, 0, 1, 2);
        assert_eq!(a.compare_to(&b), Ordering::Equal);
        assert_eq!(a.compare_to(&c), Ordering::Less);
        assert_eq!(c.compare_to(&a), Ordering::Greater);
        assert_eq!(a.compare_to(&d), Ordering::Less);
        let mut n = MapRoomNode::new(0, 0);
        n.add_edge(c);
        n.add_edge(a);
        n.add_edge(b); // equal to a: not added
        assert_eq!(n.edges().len(), 2);
        assert!(n.is_connected_to(1, 1) && n.is_connected_to(2, 1) && !n.is_connected_to(0, 1));
        assert!(n.right_node_available() && !n.left_node_available() && !n.center_node_available());
        n.del_edge(&a);
        assert_eq!(n.edges(), [c]);
    }

    /// The node rule's fallbacks: a class absent from the map is `None`; the boss room is the
    /// boss node whatever the floor; an empty map has nothing.
    #[test]
    fn start_node_fallbacks() {
        let m = map(1, 0);
        assert_eq!(
            m.start_node(16, RoomClass::MonsterRoomBoss),
            Some(BOSS_NODE)
        );
        assert_eq!(m.start_node(1, RoomClass::NeowRoom), None);
        assert_eq!(m.start_node(1, RoomClass::TreasureRoomBoss), None);
        // Row 8 is the treasure row: floor 9 finds it there, and any floor falls back to it.
        assert_eq!(
            m.start_node(9, RoomClass::TreasureRoom).map(|n| n.1),
            Some(8)
        );
        assert_eq!(
            m.start_node(1, RoomClass::TreasureRoom).map(|n| n.1),
            Some(8)
        );
        assert_eq!(
            m.start_node(15, RoomClass::TreasureRoom).map(|n| n.1),
            Some(8)
        );
        assert_eq!(
            m.start_node(1, RoomClass::MonsterRoom).map(|n| n.1),
            Some(0)
        );
        assert_eq!(m.start_node(15, RoomClass::RestRoom).map(|n| n.1), Some(14));
        let empty = DungeonMap::empty();
        assert!(empty.is_empty());
        assert_eq!(empty.find_room(0, RoomClass::MonsterRoom), None);
        assert_eq!(empty.start_node(1, RoomClass::MonsterRoom), None);
        assert!(empty.path_to(0, 0).is_empty());
        assert!(empty.path_to(BOSS_NODE.0, BOSS_NODE.1).is_empty());
    }
}
