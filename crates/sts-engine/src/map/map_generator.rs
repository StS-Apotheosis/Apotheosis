//! Java: com/megacrit/cardcrawl/map/MapGenerator.java — `generateDungeon(height, width,
//! pathDensity, rng)`: the grid, the paths (`_createPaths`, recursive from each row-0 start to
//! the boss edge), and `filterRedundantEdgesFromRow`. Every `rng` draw is `randRange`'s
//! `rng.random(max - min) + min` on `mapRng` (:270-277), in Java's order. `toString` and the
//! padding helpers are logging.

use super::{DungeonMap, MapEdge};
use crate::game::Game;
use crate::{rng, site};

/// `generateDungeon(height, width, pathDensity, rng)` (:13-22): `createNodes`, `createPaths`
/// (the "Uncertain Future" mod is off: the full `pathDensity`), `filterRedundantEdgesFromRow`.
pub fn generate_dungeon(g: &mut Game, height: i32, width: i32, path_density: i32) -> DungeonMap {
    let mut map = DungeonMap::with_nodes(height, width);
    create_paths(g, &mut map, path_density);
    filter_redundant_edges_from_row(&mut map);
    map
}

/// `filterRedundantEdgesFromRow(map)` (:24-53): on row 0, an edge whose destination an earlier
/// edge of the row (any node's) already has is deleted. `existingEdges` accumulates across the
/// row's nodes; `deleteList` is per node and may name an edge twice (the second `delEdge` is a
/// no-op).
fn filter_redundant_edges_from_row(map: &mut DungeonMap) {
    let mut existing_edges: Vec<MapEdge> = Vec::new();
    let mut delete_list: Vec<MapEdge> = Vec::new();
    for x in 0..map.width() {
        let node = map.node_mut(x, 0);
        if node.has_edges() {
            for edge in node.edges() {
                for prev_edge in &existing_edges {
                    if edge.dst_x == prev_edge.dst_x && edge.dst_y == prev_edge.dst_y {
                        delete_list.push(*edge);
                    }
                }
                existing_edges.push(*edge);
            }
            for edge in &delete_list {
                node.del_edge(edge);
            }
            delete_list.clear();
        }
    }
}

/// `createPaths(nodes, pathDensity, rng)` (:69-87): `pathDensity` paths from row 0, the second
/// one rerolled while it would start where the first did.
fn create_paths(g: &mut Game, nodes: &mut DungeonMap, path_density: i32) {
    let first_row = 0;
    let row_size = nodes.row(first_row).len() as i32 - 1;
    let mut first_starting_node = -1;
    for i in 0..path_density {
        let mut starting_node = rand_range(g, 0, row_size);
        if i == 0 {
            first_starting_node = starting_node;
        }
        while starting_node == first_starting_node && i == 1 {
            starting_node = rand_range(g, 0, row_size);
        }
        create_paths_from(g, nodes, MapEdge::new(starting_node, -1, starting_node, 0));
    }
}

/// `getMaxEdge(edges)` (:89-93): sorts the list in place (`Collections.sort`, stable) and returns
/// its last; `getMinEdge` (:95-99) its first.
fn get_max_edge(edges: &mut [MapEdge]) -> MapEdge {
    edges.sort_by(MapEdge::compare_to);
    debug_assert!(!edges.is_empty(), "Somehow the edges are empty.");
    edges[edges.len() - 1]
}

fn get_min_edge(edges: &mut [MapEdge]) -> MapEdge {
    edges.sort_by(MapEdge::compare_to);
    debug_assert!(!edges.is_empty(), "Somehow the edges are empty.");
    edges[0]
}

/// `getNodeWithMaxX(nodes)` (:101-111): the first node with the largest x; `getNodeWithMinX`
/// (:113-123) the first with the smallest.
fn get_node_with_max_x(nodes: &[(i32, i32)]) -> (i32, i32) {
    let mut max = nodes[0];
    for &node in nodes {
        if node.0 > max.0 {
            max = node;
        }
    }
    max
}

fn get_node_with_min_x(nodes: &[(i32, i32)]) -> (i32, i32) {
    let mut min = nodes[0];
    for &node in nodes {
        if node.0 < min.0 {
            min = node;
        }
    }
    min
}

/// `getCommonAncestor(node1, node2, max_depth)` (:125-150). Literal, including the `node1.x <
/// node2.y` comparison that picks the left node (Java compares x with y). Java's `assert`s run
/// only with `-ea` and are not ported. Nodes are `(x, y)`; `l_node == r_node` is identity in
/// Java, which coordinates decide.
fn get_common_ancestor(
    nodes: &DungeonMap,
    node1: (i32, i32),
    node2: (i32, i32),
    max_depth: i32,
) -> Option<(i32, i32)> {
    let (mut l_node, mut r_node) = if node1.0 < node2.1 {
        (node1, node2)
    } else {
        (node2, node1)
    };
    let mut current_y = node1.1;
    while current_y >= 0 && current_y >= node1.1 - max_depth {
        let lp = nodes.node(l_node.0, l_node.1).parents();
        let rp = nodes.node(r_node.0, r_node.1).parents();
        if lp.is_empty() || rp.is_empty() {
            return None;
        }
        l_node = get_node_with_max_x(lp);
        r_node = get_node_with_min_x(rp);
        if l_node == r_node {
            return Some(l_node);
        }
        current_y -= 1;
    }
    None
}

/// `_createPaths(nodes, edge, rng)` (:152-263): one path step from `edge`'s destination, then the
/// recursion to the next row; at the last row the boss edge to `(3, dstY + 2)`.
fn create_paths_from(g: &mut Game, nodes: &mut DungeonMap, edge: MapEdge) {
    let mut edge = edge;
    loop {
        let current_node = (edge.dst_x, edge.dst_y);
        if edge.dst_y + 1 >= nodes.height() {
            // The boss edge (:155-157): dst (3, dstY + 2); its offsets and `isBoss` are display.
            let new_edge = MapEdge::new(edge.dst_x, edge.dst_y, 3, edge.dst_y + 2);
            let n = nodes.node_mut(current_node.0, current_node.1);
            n.add_edge(new_edge);
            n.edges_mut().sort_by(MapEdge::compare_to);
            return;
        }
        let row_width = nodes.row(edge.dst_y).len() as i32;
        let row_end_node = row_width - 1;
        let (min, max) = if edge.dst_x == 0 {
            (0, 1)
        } else if edge.dst_x == row_end_node {
            (-1, 0)
        } else {
            (-1, 1)
        };
        let mut new_edge_x = edge.dst_x + rand_range(g, min, max);
        let new_edge_y = edge.dst_y + 1;
        let mut target_node_candidate = (new_edge_x, new_edge_y);
        let min_ancestor_gap = 3;
        let max_ancestor_gap = 5;
        // `parents` is the candidate's live list; nothing changes it during the loop, and a later
        // reassignment of `targetNodeCandidate` does not re-bind it (:181).
        let parents: Vec<(i32, i32)> = nodes
            .node(target_node_candidate.0, target_node_candidate.1)
            .parents()
            .to_vec();
        if !parents.is_empty() {
            for &parent in &parents {
                if parent != current_node {
                    let ancestor =
                        get_common_ancestor(nodes, parent, current_node, max_ancestor_gap);
                    if let Some(ancestor) = ancestor {
                        let ancestor_gap = new_edge_y - ancestor.1;
                        if ancestor_gap < min_ancestor_gap {
                            if target_node_candidate.0 > current_node.0 {
                                new_edge_x = edge.dst_x + rand_range(g, -1, 0);
                                if new_edge_x < 0 {
                                    new_edge_x = edge.dst_x;
                                }
                            } else if target_node_candidate.0 == current_node.0 {
                                new_edge_x = edge.dst_x + rand_range(g, -1, 1);
                                if new_edge_x > row_end_node {
                                    new_edge_x = edge.dst_x - 1;
                                } else if new_edge_x < 0 {
                                    new_edge_x = edge.dst_x + 1;
                                }
                            } else {
                                new_edge_x = edge.dst_x + rand_range(g, 0, 1);
                                if new_edge_x > row_end_node {
                                    new_edge_x = edge.dst_x;
                                }
                            }
                            target_node_candidate = (new_edge_x, new_edge_y);
                        }
                        // ancestor_gap >= max_ancestor_gap: an empty branch (:222-223).
                    }
                }
            }
        }
        if edge.dst_x != 0 {
            let left_node = nodes.node_mut(edge.dst_x - 1, edge.dst_y);
            if left_node.has_edges() {
                let right_edge_of_left_node = get_max_edge(left_node.edges_mut());
                if right_edge_of_left_node.dst_x > new_edge_x {
                    new_edge_x = right_edge_of_left_node.dst_x;
                }
            }
        }
        if edge.dst_x < row_end_node {
            let right_node = nodes.node_mut(edge.dst_x + 1, edge.dst_y);
            if right_node.has_edges() {
                let left_edge_of_right_node = get_min_edge(right_node.edges_mut());
                if left_edge_of_right_node.dst_x < new_edge_x {
                    new_edge_x = left_edge_of_right_node.dst_x;
                }
            }
        }
        target_node_candidate = (new_edge_x, new_edge_y);
        let new_edge = MapEdge::new(edge.dst_x, edge.dst_y, new_edge_x, new_edge_y);
        let n = nodes.node_mut(current_node.0, current_node.1);
        n.add_edge(new_edge);
        n.edges_mut().sort_by(MapEdge::compare_to);
        nodes
            .node_mut(target_node_candidate.0, target_node_candidate.1)
            .add_parent(current_node);
        // return _createPaths(nodes, newEdge, rng): the tail call.
        edge = new_edge;
    }
}

/// `randRange(rng, min, max)` (:270-277): `rng.random(max - min) + min` on `mapRng` (the null
/// branch never runs: the dungeon passes its stream).
fn rand_range(g: &mut Game, min: i32, max: i32) -> i32 {
    rng!(g, MapRng.random(max - min), site!("MapGenerator#randRange")) + min
}
