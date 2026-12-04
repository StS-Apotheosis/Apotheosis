//! The key forfeit (schema 1.25; [`super::StsConfig::key_forfeit`], off by default; the user's
//! decision of 2026-10-20, notes/design.md "The key forfeit (2026-10-20)"): a training rule. In a
//! run episode that plays the final act, the Heart needs the three keys at the Act-3 boss
//! (SpireHeart's door, J:events/beyond/SpireHeart.java:158; [`sts_engine::game::FinalAct::door_opens`]),
//! and a keyless Act-3 win is a loss of the Heart run. So the step after which the keys can no
//! longer all be held ends the episode: outcome FORFEIT (terminated, `ep_stats.win` 0) with
//! `ep_stats.forfeit_keys` naming the keys that step made unobtainable ([`RUBY`], [`EMERALD`],
//! [`SAPPHIRE`]). No outcome of the run changes (it was lost from that step on); the trainer gets the
//! loss at the decision that caused it. The evaluation never sets the flag, so its Heart rate stays
//! exact, and the bridge's real game plays on.
//!
//! **Only Act 3 can doom a key.** Each act's map offers all three while they are missing: every
//! act's `generateMap` assigns row 14 the rest sites (the campfire's Recall, offered while the ruby
//! is not held: J:rooms/CampfireUI.java:95-97, after the relics' vetoes, so always usable) and row 8
//! the treasure rooms (a non-boss chest adds the SAPPHIRE_KEY linked to its relic while the sapphire
//! is not held: J:rewards/chests/AbstractChest.java:92-94), and calls `setEmeraldElite` while the
//! emerald is not held (one elite node of the map gets `hasEmeraldKey`: J:dungeons/
//! AbstractDungeon.java:526-531, 541-558). So in Acts 1-2 a missed key is offered again; in Act 3
//! the boss ends the act (A20's second boss follows the first directly, `ProceedButton.
//! goToDoubleBoss`, J:ui/buttons/ProceedButton.java:104-105, 229-239: the boss node again, no room
//! between) and the door needs the keys. The rule is checked after every step (an agent's or an
//! auto step: `StsGame::apply`) of Act 3 with the final act on and a key missing, in the env's slots
//! and the search pool's alike (the pool's config is the env's), so a search line that reaches a
//! forfeit ends there; the env's auto chain stops at it.
//!
//! **Per key, after the step** (the next decision's state; [`keys_lost`]):
//! - **Emerald** (one source of truth with what the network is shown: the current node's
//!   `paths.green_key`, schema 1.19-1.20, by the one definition `paths::green_code` from the `map`
//!   and `relics` rows the encoder's own writers produce, [`super::encode::EncodeScratch::forfeit_node`]):
//!   lost when the current node's green key is
//!   UNREACHABLE (no path from it reaches the burning elite's node, a Wing Boots flight to any node
//!   of the next row counted against the charges left, J:map/MapRoomNode.java:99-111, 243-247: a
//!   MAP option whose row of `paths` read 2 strands the key, and the node moved to reads 2), or at
//!   the burning elite's node itself (its green key reads REACHABLE: the node is its own target)
//!   once its EMERALD_KEY reward can no longer be claimed: the fight is over and the reward screen
//!   does not list the key (left for the map, which the engine and the env make final: DESIGN §6's
//!   conventions, the game's map "Return" not offered; a Smoke Bomb's screen, which shows no item,
//!   J:screens/CombatRewardScreen.java:309-319, although `dropReward` added the key to the room,
//!   J:rooms/AbstractRoom.java:345, 355, J:rooms/MonsterRoomElite.java:80, 84-88).
//! - **Ruby:** lost when the decision is not a CAMPFIRE (whose options always include Recall here)
//!   and no REST node lies strictly after the current node (`paths` row 0's `rest_none`). Every
//!   node below row 14 reaches row 14's rest sites, so in practice the step is a choice other than
//!   Recall at Act 3's final campfire (Rest, Lift, Dig; Smith or Toke at their click: the env masks
//!   their grids' cancel, so the click commits, DESIGN §6 "no-op loops"), or a jump to the boss
//!   (SecretPortal) before it.
//! - **Sapphire:** lost when no chest's key can be claimed where the player stands (a TreasureRoom
//!   whose chest is still closed, or whose reward screen still lists the SAPPHIRE_KEY: claiming the
//!   linked relic marks the key done and ignored, J:rewards/RewardItem.java:310-313, so the screen
//!   drops it), no TREASURE node lies strictly after the current node on the map, and Tiny Chest
//!   (held) cannot make a `?` ahead a chest: its public counter makes the (4 - counter)-th `?` entered
//!   a TREASURE room whatever the roll (J:helpers/EventHelper.java:95-102), so a path ahead with that
//!   many `?` nodes keeps the key obtainable (with Wing Boots charged, as many rows ahead holding a
//!   `?`: conservative). A `?` the player stands in that rolled a chest counts like any chest.
//!
//! **The approximations** (each errs toward forfeiting a run that could still have won; the
//! evaluation never sets the flag, so the Heart rate stays exact):
//! - an ordinary `?` that could roll a chest (EventHelper's TREASURE outcome, 2% rising by 2% a
//!   miss) is not counted: the map shows it as EVENT, so leaving Act 3's row-8 chest without the
//!   sapphire forfeits a run a later `?` chest might have saved (rare);
//! - Wing Boots obtained later in Act 3 (a shop, a chest, an elite's relic, an event) could re-open a
//!   burning elite stranded on the drawn paths; the rule counts the charges held now. The network's
//!   `paths.green_key` has the same blind spot (one source of truth: accepted). Likewise a Tiny
//!   Chest obtained later in Act 3 is not foreseen.
//!
//! Before the act's first map click `paths` shows no current node (since schema 1.26 its row 0 is
//! the root there, a virtual node below the first row, which this rule does not read: the
//! encoder's `forfeit_node` asks for a node alone): every node of the act is ahead and nothing is
//! checked. A run that starts (a scenario row) already past a key's last chance forfeits at its
//! first step. The counts this rule reads of the current node (`rest_none`; the `?` nodes ahead,
//! for Tiny Chest) are the drawn-edge record's, as before 1.26, whose counts in the table are over
//! the paths Wing Boots' charges allow: `rest_none` is the same under any charges (the rests of
//! the last row), and the `?` nodes under charges keep their own conservative bound above.

use super::encode::EncodeScratch;
use super::view::PublicView;
use crate::schema::{DecisionKind, GREEN_KEY_HELD, GREEN_KEY_UNREACHABLE};
use sts_engine::game::Game;
use sts_engine::generated::enums::RoomPhase;
use sts_engine::generated::ids::RelicId;
use sts_engine::rewards::reward_item::RewardType;
use sts_engine::rooms::RoomClass;

/// `ep_stats.forfeit_keys`' bits (the `scalars` key columns' order: ruby, emerald, sapphire).
pub const RUBY: u8 = 1;
pub const EMERALD: u8 = 2;
pub const SAPPHIRE: u8 = 4;

/// The keys the state after a step can no longer obtain before the Act-3 boss, as
/// `ep_stats.forfeit_keys` bits (module docs); 0 when every missing key can still be held, outside
/// Act 3, without the final act, or with the three keys. `kind` is the env's next decision.
pub fn keys_lost(g: &Game, kind: DecisionKind, enc: &mut EncodeScratch) -> u8 {
    let fa = g.final_act;
    if !fa.available || g.act_num != 3 || (fa.ruby && fa.emerald && fa.sapphire) {
        return 0;
    }
    let v = PublicView::new(g);
    let Some(node) = enc.forfeit_node(&v) else {
        // Before the act's first map click: the whole act is ahead.
        return 0;
    };
    let mut lost = 0;
    if !fa.ruby && kind != DecisionKind::Campfire && !node.rest_ahead {
        lost |= RUBY;
    }
    if !fa.emerald {
        debug_assert_ne!(node.green, GREEN_KEY_HELD);
        if node.green == GREEN_KEY_UNREACHABLE
            || (at_burning_elite(g) && !emerald_claimable(g, kind))
        {
            lost |= EMERALD;
        }
    }
    if !fa.sapphire
        && !sapphire_claimable(g, kind)
        && !node.treasure_ahead
        && !tiny_chest_ahead(g, &node)
    {
        lost |= SAPPHIRE;
    }
    lost
}

/// Tiny Chest held and a `?` ahead its counter makes a chest (J:relics/TinyChest.java,
/// J:helpers/EventHelper.java:95-102: each `?` roll adds 1 to the counter and the roll that brings
/// it to 4 is TREASURE, whatever the roll; the counter is public, the `relics` row's): the k-th `?`
/// entered from here is a chest, k = 4 - counter, so the sapphire stays obtainable when a drawn path
/// from the current node holds k `?` nodes ([`super::paths::CurrentNode::events_ahead_max`]), or,
/// with Wing Boots charged, when k rows ahead hold a `?` (the most a path with flights can enter:
/// an upper bound, so the rule never forfeits a run the relic could save).
fn tiny_chest_ahead(g: &Game, node: &super::paths::CurrentNode) -> bool {
    let relics = &g.player.relics;
    let Some(tiny) = relics.iter().find(|r| r.id == RelicId::TinyChest) else {
        return false;
    };
    let k = (4 - tiny.counter.clamp(0, 3)) as u8;
    let charged = relics
        .iter()
        .any(|r| r.id == RelicId::WingedGreaves && !r.used_up && r.counter > 0);
    node.events_ahead_max >= k || (charged && node.event_rows_ahead >= k)
}

/// The player stands in the burning elite's room: an elite room on the node that holds the emerald
/// key (`AbstractDungeon.getCurrMapNode().hasEmeraldKey`, the `map` table's EMERALD node).
fn at_burning_elite(g: &Game) -> bool {
    g.room.class == RoomClass::MonsterRoomElite && sts_engine::map::curr_node_has_emerald_key(g)
}

/// In the burning elite's room: its fight goes on, or the reward screen (not left for the map) lists
/// the EMERALD_KEY unclaimed (not after a Smoke Bomb, whose screen shows no item).
fn emerald_claimable(g: &Game, kind: DecisionKind) -> bool {
    if g.room.phase == RoomPhase::Combat {
        return true;
    }
    let s = &g.ui.combat_reward;
    kind != DecisionKind::Map
        && !s.smoke
        && s.rewards
            .iter()
            .any(|r| r.ty == RewardType::EmeraldKey && !r.is_done)
}

/// In a (non-boss) treasure room, not left for the map: its chest is closed (Cursed Key's choice; the
/// env opens it otherwise), or the reward screen lists the SAPPHIRE_KEY still live (not given up by
/// the linked relic's claim).
fn sapphire_claimable(g: &Game, kind: DecisionKind) -> bool {
    if g.room.class != RoomClass::TreasureRoom || kind == DecisionKind::Map {
        return false;
    }
    if g.room.chest.as_ref().is_some_and(|c| !c.is_open) {
        return true;
    }
    let s = &g.ui.combat_reward;
    !s.smoke
        && s.rewards
            .iter()
            .any(|r| r.ty == RewardType::SapphireKey && !r.is_done && !r.ignore_reward)
}
