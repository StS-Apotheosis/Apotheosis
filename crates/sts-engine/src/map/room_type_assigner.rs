//! Java: com/megacrit/cardcrawl/map/RoomTypeAssigner.java — `assignRowAsRoomType` and
//! `distributeRoomsAcrossMap` (the room list padded with monster rooms, shuffled on `mapRng`'s
//! raw generator, then handed out by the rules). Rooms are identified by class: the room objects
//! of the list carry no state before a node is entered.

use super::DungeonMap;
use crate::game::Game;
use crate::rooms::RoomClass;

/// `assignRowAsRoomType(row, c)` (:22-32): every node of the row without a room gets one of
/// class `c` (nodes on no path included).
pub fn assign_row_as_room_type(map: &mut DungeonMap, y: i32, c: RoomClass) {
    for n in map.row_mut(y) {
        if n.room.is_none() {
            n.room = Some(c);
        }
    }
}

/// `getConnectedNonAssignedNodeCount(map)` (:34-46).
fn get_connected_non_assigned_node_count(map: &DungeonMap) -> i32 {
    let mut count = 0;
    for row in map.rows() {
        for node in row {
            if node.has_edges() && node.room.is_none() {
                count += 1;
            }
        }
    }
    count
}

/// `getSiblings(map, parents, n)` (:48-61): the destinations of the parents' edges other than
/// `n` itself (duplicates kept, as in Java).
fn get_siblings(map: &DungeonMap, parents: &[(i32, i32)], n: (i32, i32)) -> Vec<(i32, i32)> {
    let mut siblings = Vec::new();
    for &parent in parents {
        for parent_edge in map.node(parent.0, parent.1).edges() {
            let sibling = (parent_edge.dst_x, parent_edge.dst_y);
            if sibling != n {
                siblings.push(sibling);
            }
        }
    }
    siblings
}

/// `ruleSiblingMatches(siblings, roomToBeSet)` (:63-76): a sibling already holds a room of the
/// same class, for the classes Rest, Monster, Event, Elite and Shop.
fn rule_sibling_matches(map: &DungeonMap, siblings: &[(i32, i32)], room: RoomClass) -> bool {
    let applicable = matches!(
        room,
        RoomClass::RestRoom
            | RoomClass::MonsterRoom
            | RoomClass::EventRoom
            | RoomClass::MonsterRoomElite
            | RoomClass::ShopRoom
    );
    for &s in siblings {
        let sibling_room = map.node(s.0, s.1).room;
        if sibling_room.is_some() && applicable && sibling_room == Some(room) {
            return true;
        }
    }
    false
}

/// `ruleParentMatches(parents, roomToBeSet)` (:78-89): a parent already holds a room of the same
/// class, for the classes Rest, Treasure, Shop and Elite.
fn rule_parent_matches(map: &DungeonMap, parents: &[(i32, i32)], room: RoomClass) -> bool {
    let applicable = matches!(
        room,
        RoomClass::RestRoom
            | RoomClass::TreasureRoom
            | RoomClass::ShopRoom
            | RoomClass::MonsterRoomElite
    );
    for &p in parents {
        let parent_room = map.node(p.0, p.1).room;
        if parent_room.is_some() && applicable && parent_room == Some(room) {
            return true;
        }
    }
    false
}

/// `ruleAssignableToRow(n, roomToBeSet)` (:91-95): no Rest or Elite room on rows 0-4, and no
/// Rest room on rows 13 and up.
fn rule_assignable_to_row(y: i32, room: RoomClass) -> bool {
    let applicable = matches!(room, RoomClass::RestRoom | RoomClass::MonsterRoomElite);
    let applicable2 = room == RoomClass::RestRoom;
    if y <= 4 && applicable {
        false
    } else {
        y < 13 || !applicable2
    }
}

/// `getNextRoomTypeAccordingToRules(map, n, roomList)` (:97-113): the index into `room_list` of
/// the first room the rules allow at `n` (`roomList.indexOf(roomToBeSet)` is that index: rooms
/// are compared by identity).
fn get_next_room_type_according_to_rules(
    map: &DungeonMap,
    n: (i32, i32),
    room_list: &[RoomClass],
) -> Option<usize> {
    let parents = map.node(n.0, n.1).parents();
    let siblings = get_siblings(map, parents, n);
    for (i, &room) in room_list.iter().enumerate() {
        if rule_assignable_to_row(n.1, room) {
            if !rule_parent_matches(map, parents, room)
                && !rule_sibling_matches(map, &siblings, room)
            {
                return Some(i);
            }
            if n.1 == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// `lastMinuteNodeChecker(map, n)` (:115-125): every connected node still without a room gets a
/// monster room.
fn last_minute_node_checker(map: &mut DungeonMap) {
    for y in 0..map.height() {
        for node in map.row_mut(y) {
            if node.has_edges() && node.room.is_none() {
                node.room = Some(RoomClass::MonsterRoom);
            }
        }
    }
}

/// `assignRoomsToNodes(map, roomList)` (:127-138): row by row, node by node, each connected
/// room-less node takes the first room the rules allow, removed from the list.
fn assign_rooms_to_nodes(map: &mut DungeonMap, room_list: &mut Vec<RoomClass>) {
    for y in 0..map.height() {
        for x in 0..map.width() {
            let node = map.node(x, y);
            if node.has_edges()
                && node.room.is_none()
                && let Some(i) = get_next_room_type_according_to_rules(map, (x, y), room_list)
            {
                let room = room_list.remove(i);
                map.node_mut(x, y).room = Some(room);
            }
        }
    }
}

/// `distributeRoomsAcrossMap(rng, map, roomList)` (:140-159): pad the list with monster rooms up
/// to the connected room-less node count, `Collections.shuffle(roomList, rng.random)` on the
/// stream's raw `RandomXS128` (no counter increment, no trace record: it bypasses the game's
/// `Random` wrapper), assign, then the last-minute check. The "larger than the number of
/// connected nodes" warning is logging.
pub fn distribute_rooms_across_map(
    g: &mut Game,
    map: &mut DungeonMap,
    room_list: &mut Vec<RoomClass>,
) {
    let node_count = get_connected_non_assigned_node_count(map);
    while (room_list.len() as i32) < node_count {
        room_list.push(RoomClass::MonsterRoom);
    }
    // Collections.shuffle(list, rnd): for i from size down to 2, swap(i - 1, rnd.nextInt(i));
    // RandomXS128.nextInt(n) is (int) nextLong(n) (libGDX).
    // Not Java: crate::world (the raw draws below pass no `rng!`).
    crate::world::mark(g, crate::world::WorldRead::Draw);
    let xs = g.rng.map.raw();
    for i in (2..=room_list.len()).rev() {
        let j = xs.next_int_bounded(i as i32) as usize;
        room_list.swap(i - 1, j);
    }
    assign_rooms_to_nodes(map, room_list);
    // "#### Unassigned Rooms:" logging
    last_minute_node_checker(map);
}
