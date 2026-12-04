//! Java: com/megacrit/cardcrawl/screens/DungeonMapScreen.java, map/MapRoomNode.java (`update`,
//! the node click) and map/DungeonMap.java (`update`, the boss click) — the map's logic: which
//! nodes can be chosen and what a choice does (`nextRoom`, the path, `nextRoomTransitionStart`).
//! Scrolling, hover, colours, the legend, the reticle and the `MapCircleEffect` are display;
//! the node's 0.25 s `animWaitTimer` is a sequential gate (R-GATE, DESIGN §4.8): the pick starts
//! the transition in its own pass, and the next pass's fading stage enters the room.
//!
//! **Inputs.** The oracle's `opt i` clicks the i-th selectable node in `AbstractDungeon.map` order
//! (rows bottom-up, then x), or the boss icon after row 14 (`opt 0`); `input::apply_input` stores
//! the click in [`DungeonMapScreen::click`] and [`update`] consumes it in the next pass's MAP
//! screen stage.

use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::{CurrentScreen, RoomPhase};
use crate::generated::ids::RelicId;
use crate::map::winged_is_connected_to;
use crate::relics;
use crate::rooms::RoomClass;
use crate::ui::{cancel_button, proceed_button};

/// A click on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapClick {
    /// The node at `(x, y)` (`dungeonMapScreen.clicked` with the node hovered).
    Node(i32, i32),
    /// The boss icon (`map.bossHb.hovered && justClickedLeft`).
    Boss,
}

/// `AbstractDungeon.dungeonMapScreen`: the logic fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DungeonMapScreen {
    /// `dismissable` (:33): false after `open(true)` (the act's opening scroll), true after a
    /// first-row click or `open(false)`; read by `closeCurrentScreen`'s MAP case and
    /// `openPreviousScreen`.
    pub dismissable: bool,
    /// Not Java: the click injected at the current decision (see the module docs).
    pub click: Option<MapClick>,
}

/// `open(doScrollingAnimation)` (:303-350): `releaseCard`, `clicked = false`, `map.show()`,
/// `dismissable = !doScrollingAnimation`; without the animation the overlay cancel button shows
/// ("Return"); `screen = MAP`, `isScreenUp = true`, Proceed hidden, the combat panels and the
/// end-turn button hidden (display), the black screen, `updateImage()` (the visible nodes:
/// display). The opening scroll (`doScrollingAnimation`) adds a `LevelTransitionTextOverlayEffect`
/// (cosmetic). Sounds draw `MathUtils.randomBoolean` (unseeded).
pub fn open(g: &mut Game, do_scrolling_animation: bool) {
    // mapNodeHb = null, mapScrollUpperLimit: controller and scrolling
    crate::characters::abstract_player::release_card(g);
    // legend, justClickedLeft, clickTimer, grabbedScreen, unhoverHitboxes, map.show(): display
    g.ui.map_screen.click = None;
    g.ui.map_screen.dismissable = !do_scrolling_animation;
    if !do_scrolling_animation {
        cancel_button::show(g);
        // offsetY: scrolling
    }
    // dynamicBanner.hide(): display
    g.ui.screen = CurrentScreen::Map;
    g.ui.is_screen_up = true;
    proceed_button::hide(g);
    // overlayMenu.hideCombatPanels(), endTurnButton.hide(), showBlackScreen(), updateImage():
    // display
}

/// `close()` (:352-356): `map.hide()` (display), the overlay cancel button hidden, `clicked =
/// false`.
pub fn close(g: &mut Game) {
    cancel_button::hide(g);
    g.ui.map_screen.click = None;
}

/// `closeInstantly()` (:358-365): `map.hideInstantly()` (display), the cancel button hidden
/// instantly, `clicked = false`.
pub fn close_instantly(g: &mut Game) {
    cancel_button::hide_instantly(g);
    g.ui.map_screen.click = None;
}

/// `DungeonMapScreen.update()` (:62-117): `map.update()` (the boss click, J:map/DungeonMap.java:
/// 53-88) and, while a screen is up, the visible nodes' `update()` (the node click and its
/// gate, J:map/MapRoomNode.java:170-320). Everything else (scrolling, the mouse, controller) is
/// display and input. The click is consumed here, in the MAP screen stage; from the NONE stage
/// (:2160) nothing is clickable (`screen != MAP`, `!isScreenUp`).
pub fn update(g: &mut Game) {
    if g.ui.screen != CurrentScreen::Map || !g.ui.is_screen_up {
        return;
    }
    let Some(click) = g.ui.map_screen.click.take() else {
        return;
    };
    match click {
        MapClick::Boss => boss_click(g),
        MapClick::Node(x, y) => node_click(g, x, y),
    }
}

/// Whether the boss icon is clickable from the current node (J:map/DungeonMap.java:61): on row 14,
/// or on row 2 of TheEnding's map (Act 4, behind the final act: the elite's row). The env's map
/// view reads it for the boss node's `reachable` bit.
pub fn boss_row(g: &Game) -> bool {
    let cy = g.curr_map_node.1;
    cy == 14 || (g.act_num == 4 && cy == 2)
}

/// `DungeonMap.update()`'s click (J:map/DungeonMap.java:59-88): with the room COMPLETE and the
/// current node on row 14 (row 2 in TheEnding), the boss icon marks the current node and its
/// edges taken, builds the boss node `(-1, 15)` with a `MonsterRoomBoss`, extends the path and
/// starts the transition.
fn boss_click(g: &mut Game) {
    if g.room.phase != RoomPhase::Complete || !boss_row(g) {
        return;
    }
    let (cx, cy) = g.curr_map_node;
    if g.map.get(cx, cy).is_some() {
        let node = g.map.node_mut(cx, cy);
        node.taken = true;
        for e in node.edges_mut() {
            e.mark_as_taken();
        }
    }
    // InputHelper.justClickedLeft = false; music: display
    g.next_room = Some(crate::map::BOSS_NODE);
    g.next_room_class = Some(RoomClass::MonsterRoomBoss);
    if g.path_y.len() > 1 {
        let lx = *g.path_x.last().expect("pathX as long as pathY");
        let ly = *g.path_y.last().expect("pathY non-empty");
        g.path_x.push(lx);
        g.path_y.push(ly + 1);
    } else {
        g.path_x.push(crate::map::BOSS_PATH_ENTRY.0);
        g.path_y.push(crate::map::BOSS_PATH_ENTRY.1);
    }
    abstract_dungeon::next_room_transition_start(g);
    // bossHb.hovered = false: display
}

/// `MapRoomNode.update()`'s click (J:map/MapRoomNode.java:220-262, 291-310) and the expiry of
/// its `animWaitTimer` (:170-203) in the same pass (R-GATE): a connected node (or a winged one,
/// which spends a Wing Boots charge) or, before the first room, a row-0 node.
fn node_click(g: &mut Game, x: i32, y: i32) {
    if g.room.phase != RoomPhase::Complete {
        return;
    }
    let (cx, cy) = g.curr_map_node;
    let normal = g.map.get(cx, cy).is_some_and(|n| n.is_connected_to(x, y));
    let winged = winged_is_connected_to(g, cx, cy, y);
    let first_row = !g.first_room_chosen && y == 0;
    if normal || winged {
        // :226-230 sounds, clicked = false, clickTimer = 0: display
        if !normal
            && winged
            && let Some(i) =
                crate::characters::abstract_player::get_relic(g, RelicId::WingedGreaves)
        {
            g.player.relics[i].counter -= 1;
            if g.player.relics[i].counter <= 0 {
                relics::set_counter(g, i, -2);
            }
        }
        // MapCircleEffect, FadeWipeParticle: cosmetic; animWaitTimer = 0.25F
        // :259-261 CardCrawlGame.mysteryMachine++ for an EventRoom: a profile statistic
    } else if first_row {
        // :291-310 sounds, clicked = false, clickTimer = 0: display
        g.ui.map_screen.dismissable = true;
        g.first_room_chosen = true;
        // MapCircleEffect, FadeWipeParticle: cosmetic; animWaitTimer = 0.25F
    } else {
        return;
    }
    // The timer's expiry (:170-203), in this pass.
    // `if (!firstRoomChosen) setCurrMapNode(this)` (:172-173) is dead: the first-row click set
    // `firstRoomChosen` above, and a connected click needs a current node.
    debug_assert!(
        g.first_room_chosen,
        "a map click before the first room was chosen"
    );
    if g.map.get(cx, cy).is_some() {
        g.map.node_mut(cx, cy).taken = true;
    }
    if g.map.get(cx, cy).is_some()
        && let Some(e) = g.map.node_mut(cx, cy).edge_connected_to(x, y)
    {
        e.mark_as_taken();
    }
    g.next_room = Some((x, y));
    g.next_room_class = g.map.get(x, y).and_then(|n| n.room);
    g.path_x.push(x);
    g.path_y.push(y);
    // metricData.path_taken: metrics
    if !g.is_dungeon_beaten {
        abstract_dungeon::next_room_transition_start(g);
        // music.fadeOutTempBGM(): audio
    }
}

/// The clickable nodes of a MAP decision, in the oracle's order (`Decisions.map`): the boss icon
/// alone from row 14 (row 2 in TheEnding); else every node of `AbstractDungeon.map` (rows bottom-up, then x) that has
/// edges, has a room, and is a row-0 node before the first room or else connected (or
/// winged-connected) to the current node. Nothing when the room is not COMPLETE.
///
/// A node without edges is never clickable: `update()` runs `MapRoomNode.update` (the click) only
/// for `visibleMapNodes` (:86-90), which `updateImage()` fills with the nodes that have edges
/// (:263-272; it is also all that `render` draws). `assignRowAsRoomType` gives every node of rows
/// 0, 8 and 14 a room, edges or not (J:dungeons/AbstractDungeon.java:526-531), and
/// `wingedIsConnectedTo` accepts any node of the next row (J:map/MapRoomNode.java:99-111), so
/// with Wing Boots charged an edge-less row-8 or row-14 node passes every other test here. A
/// row-14 node on a path has an edge: the boss edge to `(3, 16)` (J:map/MapGenerator.java:
/// 156-160).
pub fn legal(g: &Game, mut push: impl FnMut(MapClick)) {
    if g.room.phase != RoomPhase::Complete {
        return;
    }
    let (cx, cy) = g.curr_map_node;
    if boss_row(g) {
        push(MapClick::Boss);
        return;
    }
    for row in g.map.rows() {
        for n in row {
            if !n.has_edges() {
                continue;
            }
            let ok = if !g.first_room_chosen {
                n.y == 0
            } else {
                g.map
                    .get(cx, cy)
                    .is_some_and(|c| c.is_connected_to(n.x, n.y))
                    || winged_is_connected_to(g, cx, cy, n.y)
            };
            if !ok || n.room.is_none() {
                continue;
            }
            push(MapClick::Node(n.x, n.y));
        }
    }
}
