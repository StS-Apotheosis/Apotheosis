//! Java: (none: DESIGN §4.8 and §4.11) — the time-free engine's canonical points: `busy` (Java's
//! real idleness), the release-point test (R-DEATH/R-ESCAPE, the same test the oracle's O3
//! applies), the decision predicate D ∧ Q, and the settle loop with the decision boundary (R-FX).

use crate::actions::Action;
use crate::coverage;
use crate::dungeons::abstract_dungeon;
use crate::game::{EngineError, Game, Outcome};
use crate::generated::enums::{CurrentScreen, RoomPhase};
use crate::monsters::monster_group;
use crate::relics::{self, EquipState};
use crate::rooms::RoomClass;
use crate::vfx;

/// The kind of a decision (the names of `sts_env::schema::DecisionKind`, protocol.md §6.1).
///
/// The out-of-combat kinds (M3) carry the oracle's protocol names (notes/archive/m3.review.md item 9):
/// the grid outside combat is `GRID_SELECT` on the wire (the env's DECK_SELECT, kind 14, is a
/// GRID_SELECT at `room.phase != COMBAT`). Each M3 track adds the D arm (`d_screens`) and the Q
/// clause that detects its kinds; the variants exist here so every track names them alike (M3
/// plan "Shared interfaces").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionKind {
    CombatTurn,
    Terminal,
    /// The in-combat hand select (`HandCardSelectScreen`).
    HandSelect,
    /// The in-combat grid select (`GridCardSelectScreen`).
    GridSelect,
    /// The in-combat choice of one card (`CardRewardScreen` opened by `customCombatOpen`).
    CardChoice,
    /// Neow's dialog (`NeowRoom`; track D).
    Neow,
    /// The map screen, or a done room whose only way on is Proceed (`confirm`; track B).
    Map,
    /// An event's dialog (`EventRoom`; track D).
    Event,
    /// Match and Keep's board (`GremlinMatchGame`; track D).
    MatchGame,
    /// The reward screen (`CombatRewardScreen`; track C).
    CombatReward,
    /// The card reward screen out of combat (`CardRewardScreen` from a reward item; track C).
    CardReward,
    /// The boss relic screen (`BossRelicSelectScreen`; track B).
    BossRelic,
    /// The shop room (the merchant) or the shop screen (`ShopScreen`; track S).
    Shop,
    /// The rest site's options (`CampfireUI`; track B).
    Campfire,
    /// The grid select outside combat (upgrade, remove, transform, purge; protocol name
    /// `GRID_SELECT`; tracks B, D, S).
    DeckSelect,
    /// A chest to open (Cursed Key; track B).
    Chest,
}

impl DecisionKind {
    pub const fn protocol_name(self) -> &'static str {
        match self {
            DecisionKind::CombatTurn => "COMBAT_TURN",
            DecisionKind::Terminal => "TERMINAL",
            DecisionKind::HandSelect => "HAND_SELECT",
            DecisionKind::GridSelect => "GRID_SELECT",
            DecisionKind::CardChoice => "CARD_CHOICE",
            DecisionKind::Neow => "NEOW",
            DecisionKind::Map => "MAP",
            DecisionKind::Event => "EVENT",
            DecisionKind::MatchGame => "MATCH_GAME",
            DecisionKind::CombatReward => "COMBAT_REWARD",
            DecisionKind::CardReward => "CARD_REWARD",
            DecisionKind::BossRelic => "BOSS_RELIC",
            DecisionKind::Shop => "SHOP",
            DecisionKind::Campfire => "CAMPFIRE",
            // The oracle's name for the grid outside combat (protocol.md §6.1).
            DecisionKind::DeckSelect => "GRID_SELECT",
            DecisionKind::Chest => "CHEST",
        }
    }

    /// Whether the kind is one of the combat decisions (COMBAT_TURN and the in-combat select
    /// screens), where the potion verbs follow protocol.md §7.2; the others are out of combat
    /// (§7.3).
    pub const fn in_combat(self) -> bool {
        matches!(
            self,
            DecisionKind::CombatTurn
                | DecisionKind::HandSelect
                | DecisionKind::GridSelect
                | DecisionKind::CardChoice
        )
    }
}

/// A decision exposed by [`run_until_decision`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    CombatTurn,
    Terminal(Outcome),
    /// A select screen is up: its picks and confirm are the inputs (DESIGN §4.10).
    HandSelect,
    GridSelect,
    CardChoice,
    /// The out-of-combat decisions (M3; the kinds of [`DecisionKind`]).
    Neow,
    Map,
    Event,
    MatchGame,
    CombatReward,
    CardReward,
    BossRelic,
    Shop,
    Campfire,
    DeckSelect,
    Chest,
    /// The engine stopped on an error (never a game outcome; not in the protocol).
    Error(EngineError),
}

impl Decision {
    pub fn kind(&self) -> Option<DecisionKind> {
        match self {
            Decision::CombatTurn => Some(DecisionKind::CombatTurn),
            Decision::Terminal(_) => Some(DecisionKind::Terminal),
            Decision::HandSelect => Some(DecisionKind::HandSelect),
            Decision::GridSelect => Some(DecisionKind::GridSelect),
            Decision::CardChoice => Some(DecisionKind::CardChoice),
            Decision::Neow => Some(DecisionKind::Neow),
            Decision::Map => Some(DecisionKind::Map),
            Decision::Event => Some(DecisionKind::Event),
            Decision::MatchGame => Some(DecisionKind::MatchGame),
            Decision::CombatReward => Some(DecisionKind::CombatReward),
            Decision::CardReward => Some(DecisionKind::CardReward),
            Decision::BossRelic => Some(DecisionKind::BossRelic),
            Decision::Shop => Some(DecisionKind::Shop),
            Decision::Campfire => Some(DecisionKind::Campfire),
            Decision::DeckSelect => Some(DecisionKind::DeckSelect),
            Decision::Chest => Some(DecisionKind::Chest),
            Decision::Error(_) => None,
        }
    }

    /// The non-terminal, non-error decision of a kind.
    pub fn of_kind(k: DecisionKind) -> Option<Decision> {
        Some(match k {
            DecisionKind::CombatTurn => Decision::CombatTurn,
            DecisionKind::Terminal => return None,
            DecisionKind::HandSelect => Decision::HandSelect,
            DecisionKind::GridSelect => Decision::GridSelect,
            DecisionKind::CardChoice => Decision::CardChoice,
            DecisionKind::Neow => Decision::Neow,
            DecisionKind::Map => Decision::Map,
            DecisionKind::Event => Decision::Event,
            DecisionKind::MatchGame => Decision::MatchGame,
            DecisionKind::CombatReward => Decision::CombatReward,
            DecisionKind::CardReward => Decision::CardReward,
            DecisionKind::BossRelic => Decision::BossRelic,
            DecisionKind::Shop => Decision::Shop,
            DecisionKind::Campfire => Decision::Campfire,
            DecisionKind::DeckSelect => Decision::DeckSelect,
            DecisionKind::Chest => Decision::Chest,
        })
    }
}

/// `busy(g)`: Java's real idleness, identical in both engines (DESIGN §4.8).
pub fn busy(g: &Game) -> bool {
    let am = &g.am;
    let basically_dead = monster_group::are_monsters_basically_dead(g);
    am.phase == crate::actions::game_action_manager::AmPhase::ExecutingActions
        || !am.actions.is_empty()
        || !am.pre_turn_actions.is_empty()
        || !am.card_queue.is_empty()
        || !am.monster_queue.is_empty()
        || !am.monster_attacks_queued
        || (am.turn_has_ended && !basically_dead)
        || (g.player.end_turn_queued && !basically_dead && g.player.c.hp > 0)
        || g.player.is_ending_turn
        || g.room.combat_start_pending
}

/// The release-point test at a pass boundary (DESIGN §4.8): COMBAT, a screen under which
/// `room.update()` runs, and idle or a HAND_SELECT up. It also records whether a player escape
/// is pending at the boundary.
///
/// Not Java (the golden test's bridge only): an armed tail cut that is due makes the boundary a
/// release point with the queue still busy ([`tail_cut_due`]).
pub fn release_point(g: &Game) -> crate::game::Release {
    let point = g.room.phase == RoomPhase::Combat
        && matches!(
            g.ui.screen,
            CurrentScreen::None | CurrentScreen::NoInteract | CurrentScreen::HandSelect
        )
        && (!busy(g) || g.ui.is_screen_up || tail_cut_due(g));
    crate::game::Release {
        point,
        player_escape_pending: g.player.c.is_escaping,
        // Only read by a debug assertion (monster_group::update_at_release_point).
        pending_monsters: if cfg!(debug_assertions) {
            pending_monsters(g)
        } else {
            0
        },
        finalising: false,
    }
}

/// The monsters whose death or escape waits for a release point (R-DEATH/R-ESCAPE).
pub fn pending_monsters(g: &Game) -> u32 {
    g.mons
        .list
        .iter()
        .filter(|m| m.pending_death() || m.pending_escape())
        .count() as u32
}

/// Not Java (the golden test's bridge only; [`crate::game::TailCut`]): the fight is won and its
/// end waits for a release point: every monster is dying or escaping, at least one death or
/// escape is pending, and its finalisation would run `endBattle` (not `isBattleOver` yet, not
/// `cannotLose`). In the real game the death and escape timers run from here against whatever
/// the action manager still holds (the post-kill tail).
pub fn post_kill_pending(g: &Game) -> bool {
    !g.room.is_battle_over
        && !g.room.cannot_lose
        && monster_group::are_monsters_basically_dead(g)
        && pending_monsters(g) > 0
}

/// Not Java (the golden test's bridge only; [`crate::game::TailCut`]): the armed cut has no call
/// left for a pending fight end's tail, so the next pass boundary where `room.update()` runs is a
/// release point whatever the action manager still holds: the pending deaths and escapes finalise
/// there, and `endBattle`'s `am.clear()` drops the rest of the queue, as the real game's expired
/// timer does at a frame's start (J:monsters/MonsterGroup.java's `update` runs before the action
/// manager's, J:rooms/AbstractRoom.java:223-231). Always false unarmed.
pub fn tail_cut_due(g: &Game) -> bool {
    g.tail_cut.left == Some(0) && post_kill_pending(g)
}

/// D (combat turn): the spike's predicate (DESIGN §4.11).
pub fn d_combat_turn(g: &Game) -> bool {
    let am = &g.am;
    g.room.phase == RoomPhase::Combat
        && !g.ui.is_screen_up
        && am.phase == crate::actions::game_action_manager::AmPhase::WaitingOnUser
        && am.current.is_none()
        && am.actions.is_empty()
        && am.pre_turn_actions.is_empty()
        && am.card_queue.is_empty()
        && am.monster_queue.is_empty()
        && !am.turn_has_ended
        && !g.player.end_turn_queued
        && !g.player.is_ending_turn
        && g.ui.end_turn_enabled
        && !g.room.is_battle_over
        // A potion input injected at this decision and not yet consumed by the top panel is part
        // of that decision's step: no decision until the next pass has run it.
        && g.ui.potion_pop_up.click.is_none()
}

/// Whether a click injected at the previous decision is still unconsumed by its screen's or
/// button's `update()`: it is part of that decision's step, so no decision until it is consumed.
fn click_pending(g: &Game) -> bool {
    g.ui.hand_select.click.is_some()
        || g.ui.grid.click.is_some()
        || g.ui.card_reward.click.is_some()
        || g.ui.combat_reward.click.is_some()
        || g.ui.proceed.clicked
        || g.ui.cancel_button.clicked
        || g.ui.potion_pop_up.click.is_some()
        || g.ui.map_button_clicked
        || g.ui.deck_button_clicked
        || g.ui.map_screen.click.is_some()
        || g.ui.boss_relic.click.is_some()
        || g.room.campfire.as_ref().is_some_and(|c| c.click.is_some())
        || g.room.chest.as_ref().is_some_and(|c| c.click)
        || g.room
            .event
            .as_ref()
            .is_some_and(|e| e.click.is_some() || e.dialog.options.iter().any(|o| o.pressed))
        || g.ui.shop_screen.click.is_some()
        || g.room
            .shop
            .as_ref()
            .and_then(|s| s.merchant.as_ref())
            .is_some_and(|m| m.clicked)
}

/// D (screens, DESIGN §4.11), the oracle's `Decisions.detect` (java/oracle/src/sts/oracle/
/// Decisions.java): with `isScreenUp`, by screen: HAND_SELECT, GRID (GRID_SELECT on a pile,
/// DECK_SELECT on the master deck), CARD_REWARD in COMBAT (CARD_CHOICE), MAP (the room COMPLETE),
/// BOSS_REWARD (no relic obtained yet), COMBAT_REWARD, CARD_REWARD out of combat, SHOP (the
/// shop screen; the oracle's `shop()` waits for the rug to slide in: readiness). With no screen
/// up and the room not in COMBAT: the event (track D), a rest site's usable options, a closed
/// chest, the shop room (SHOP once its Proceed is shown, as the oracle's `shopRoom()`), or
/// Proceed in a done room (MAP with `confirm`). Each needs at least one legal input (the oracle
/// keeps pumping otherwise).
pub fn d_screens(g: &Game) -> Option<DecisionKind> {
    if click_pending(g) {
        return None;
    }
    let mut any = false;
    if g.ui.is_screen_up {
        return match g.ui.screen {
            CurrentScreen::HandSelect => {
                crate::screens::hand_card_select_screen::legal(g, |_| any = true);
                any.then_some(DecisionKind::HandSelect)
            }
            CurrentScreen::Grid => {
                crate::screens::grid_select_screen::legal(g, |_| any = true);
                // A master-deck group or the confirmation grid's new cards (Calling Bell,
                // Pandora's Box): out of combat, DECK_SELECT (GRID_SELECT on the wire).
                let kind = if g.ui.grid.deck_target.is_some() || g.ui.grid.arena_target.is_some() {
                    DecisionKind::DeckSelect
                } else {
                    DecisionKind::GridSelect
                };
                any.then_some(kind)
            }
            CurrentScreen::CardReward => {
                crate::screens::card_reward_screen::legal(g, |_| any = true);
                any.then_some(if g.room.phase == RoomPhase::Combat {
                    DecisionKind::CardChoice
                } else {
                    DecisionKind::CardReward
                })
            }
            CurrentScreen::CombatReward => {
                crate::screens::combat_reward_screen::legal(g, |_| any = true);
                any.then_some(DecisionKind::CombatReward)
            }
            CurrentScreen::Map => {
                crate::screens::dungeon_map_screen::legal(g, |_| any = true);
                any.then_some(DecisionKind::Map)
            }
            CurrentScreen::BossReward => {
                crate::screens::boss_relic_select_screen::legal(g, |_| any = true);
                any.then_some(DecisionKind::BossRelic)
            }
            CurrentScreen::Shop => {
                crate::shop::shop_screen::legal(g, |_, _| any = true);
                // `skip`: the overlay cancel button ("Leave").
                (any || !g.ui.cancel_button.hidden).then_some(DecisionKind::Shop)
            }
            _ => None,
        };
    }
    if g.ui.screen != CurrentScreen::None || g.room.phase == RoomPhase::Combat {
        return None;
    }
    // `r.event != null && (phase == EVENT || event.hasFocus)`: the room's event (its special
    // decision, else its dialog), detected before the campfire, chest and Proceed branches
    // (`Decisions.detect`, java/oracle/src/sts/oracle/Decisions.java:150-172).
    if let Some(kind) = crate::events::decision(g) {
        return Some(kind);
    }
    match g.room.class {
        RoomClass::RestRoom if g.room.phase == RoomPhase::Incomplete => {
            let ready =
                g.room.campfire.as_ref().is_some_and(|c| {
                    !c.something_selected && !c.hidden && c.usable().next().is_some()
                });
            if ready {
                return Some(DecisionKind::Campfire);
            }
        }
        // The closed chest, once the COMPLETE room's Proceed is shown (the oracle's
        // `Decisions.chest` waits for the pop-out: readiness, DESIGN §4.8), so that `confirm`
        // is on both sides' lists (notes/archive/m3.review.md item 15).
        RoomClass::TreasureRoom | RoomClass::TreasureRoomBoss
            if g.room.chest.as_ref().is_some_and(|c| !c.is_open) && !g.ui.proceed.hidden =>
        {
            return Some(DecisionKind::Chest);
        }
        // The shop room, once its Proceed is shown (the oracle's `shopRoom()` waits for the
        // pop-out: readiness, DESIGN §4.8): `opt 0` (the merchant) and `confirm`. A shop room is
        // never MAP: Java's `else if` chain stops at `r instanceof ShopRoom`.
        RoomClass::ShopRoom => {
            return (!g.ui.proceed.hidden).then_some(DecisionKind::Shop);
        }
        _ => {}
    }
    if g.room.phase == RoomPhase::Complete && !g.ui.proceed.hidden {
        return Some(DecisionKind::Map);
    }
    None
}

/// The kind of the non-terminal decision D ∧ Q holds for now, if any (the DEFERRED effects of
/// the decision boundary aside).
pub fn decision_now(g: &Game) -> Option<DecisionKind> {
    let kind = if d_combat_turn(g) {
        q(g).then_some(DecisionKind::CombatTurn)
    } else {
        d_screens(g).filter(|_| q(g))
    };
    // No decision sees an ObtainPotionAction current or queued: the oracle gate's allowlist of
    // its undeclared `potion` (`UNDECLARED_ALLOWED` in xtask/src/oracle_gate.rs; canonical_state
    // has no potion type) rests on it. In combat only Entropic Brew queues one, from the potion
    // verbs, which the engine offers at COMBAT_TURN only, on an idle queue. Java also allows the
    // brew at a select screen (J:ui/panels/PotionPopUp.java:259, `!isScreenUp || canUse()`), where
    // the suspended action would keep the obtains queued at the next decision: a potion verb
    // there needs a potion canonical type (and the field declared) first.
    debug_assert!(
        kind.is_none()
            || !g
                .am
                .current
                .iter()
                .chain(g.am.actions.iter())
                .any(|a| matches!(a, Action::ObtainPotion(_))),
        "an ObtainPotionAction is queued at a {kind:?} decision (its potion is not dumped)"
    );
    kind
}

/// Q (logic quiescence, DESIGN §4.11), for the combat subset.
pub fn q(g: &Game) -> bool {
    // 1. combat-start window closed
    if g.room.combat_start_pending {
        return false;
    }
    // 2. no IMMEDIATE or PROCESS logic effect
    if vfx::immediate_or_process_pending(g) {
        return false;
    }
    // 3. no relic fly-in pending (R-RELIC), and no spawned relic still in the room's list
    if g.player
        .relics
        .iter()
        .any(|r| r.equip() == EquipState::Pending)
        || !g.room.relics.is_empty()
    {
        return false;
    }
    // 4. not isBattleOver with the end-battle block pending: the block moves the phase to
    //    COMPLETE (under `stop = combat_end` it sets the outcome instead)
    if g.room.is_battle_over && g.room.phase == RoomPhase::Combat && g.outcome.is_none() {
        return false;
    }
    // 5. where room.update() runs, no pending death or escape
    let room_update_runs = matches!(
        g.ui.screen,
        CurrentScreen::None | CurrentScreen::NoInteract | CurrentScreen::HandSelect
    );
    if g.room.phase == RoomPhase::Combat
        && room_update_runs
        && (g
            .mons
            .list
            .iter()
            .any(|m| m.pending_death() || m.pending_escape())
            || g.player.c.is_escaping)
    {
        return false;
    }
    // 6. screen readiness: no pending R-GATE step (a room transition's fade); once the grid has
    //    closed, no consumer that runs in the coming passes still has its selection to read
    //    ([`grid_selection_consumer_runs`]).
    if g.is_fading_out {
        return false;
    }
    if g.ui.screen != CurrentScreen::Grid && grid_pick_pending(g) && grid_selection_consumer_runs(g)
    {
        return false;
    }
    // 7. no pending R-GATE step of the room's event (Match and Keep's resolution, the Wheel's
    //    result; `EventClass::gate_pending`).
    if crate::events::gate_pending(g) {
        return false;
    }
    true
}

/// Whether the grid select holds a selection (`gridSelectScreen.selectedCards` non-empty: a pile
/// grid's `selected`, a master-deck grid's `deck_selected`).
pub fn grid_pick_pending(g: &Game) -> bool {
    !g.ui.grid.selected.is_empty() || !g.ui.grid.deck_selected.is_empty()
}

/// The room key of [`Game::grid_pick_room`]: the act and the current map node.
fn room_key(g: &Game) -> (i32, i32, i32) {
    (g.act_num, g.curr_map_node.0, g.curr_map_node.1)
}

/// What [`track_grid_pick`] stops the episode with (`EngineError::Unimplemented`).
pub const GRID_PICK_LEFT_ROOM: &str =
    "a grid selection carried out of its room (docs/DEVIATIONS.md §7)";

/// Not Java (an unsupported path's stop; the M3 exit's F4, the user's decision of 2026-10-05):
/// at the end of every pass, the room a non-empty selection was first seen in, forgotten once
/// the selection is empty; a selection still held at a pass's end in another room stops the
/// episode with [`GRID_PICK_LEFT_ROOM`]. The one known way there: a purge bought in a shop whose
/// reward screen (Orrery's or Cauldron's) still holds items closes back to COMBAT_REWARD
/// (`closeCurrentScreen`'s GRID case, J:dungeons/AbstractDungeon.java:2512-2516), and the map
/// takes the player out before the reward screen's cancel lets `ShopRoom.updatePurge` run
/// (J:rooms/ShopRoom.java:59-72). Java keeps the pick in `gridSelectScreen.selectedCards`, unpaid,
/// until the next shop's `ShopRoom.updatePurge` (or an event's poll, a CampfireTokeEffect)
/// consumes it or the next grid's `open` clears it; the engine does not model that (Q item 6
/// would wait for a consumer in the next room for ever: PassCap), and the env masks the purge
/// there (`sts_env::sts::reopen::purge_unsupported`). A faithful model is kept on the branch
/// `m3/exit-f4-faithful`.
pub fn track_grid_pick(g: &mut Game) {
    if !grid_pick_pending(g) {
        g.grid_pick_room = None;
        return;
    }
    let room = room_key(g);
    match g.grid_pick_room {
        None => g.grid_pick_room = Some(room),
        Some(k) if k != room => crate::content_missing(g, GRID_PICK_LEFT_ROOM),
        Some(_) => {}
    }
}

/// Q item 6's consumers of a closed grid's selection (`gridSelectScreen.selectedCards`, which
/// the grid's confirm fills in the screen stage): whether one of them runs in the coming passes
/// on the current screen (the stage dispatch of `AbstractDungeon.update`,
/// J:dungeons/AbstractDungeon.java:2157-2281, as [`crate::dungeons::abstract_dungeon::pass`]
/// ports it). A selection no consumer reads stays where it is until an input changes the screen,
/// which is what the real game shows: Cauldron's reward screen in a shop, with potions left on
/// it, takes the purge grid's confirm back to COMBAT_REWARD (`closeCurrentScreen`'s GRID case,
/// :2512-2516), where only `combatRewardScreen.update()` runs (:2204-2206); the purge waits for
/// the reward screen's cancel and then `ShopRoom.updatePurge` (J:rooms/ShopRoom.java:50-72);
/// leaving the room with it stops the episode instead ([`track_grid_pick`]).
/// - **The room's update** runs at NO_INTERACT, NONE (:2158-2163), FTUE (:2165-2170),
///   BOSS_REWARD and HAND_SELECT (:2207-2214): combat's resumed action (the action manager,
///   J:rooms/AbstractRoom.java:230-231), the events' and Neow's polls (J:rooms/EventRoom.java:
///   26-30, J:neow/NeowRoom.java:20-24), `ShopRoom.updatePurge`. Some of these readers also
///   need `!isScreenUp` (the action manager, the effects stage's CampfireSmithEffect and
///   CampfireTokeEffect, J:vfx/campfire/CampfireSmithEffect.java:41, CampfireTokeEffect.java:40:
///   PROCESS effects Q item 2 waits for anyway) and some do not (`ShopRoom.updatePurge`, Cleric,
///   Bonfire, Note For Yourself, `NeowReward.update`: J:events/exordium/Cleric.java:58,
///   J:events/shrines/Bonfire.java:43, J:neow/NeowReward.java:122-124); the rule waits on every
///   screen where the room's update runs, as before.
/// - **The shop screen's update** at SHOP (:2215-2217): `ShopScreen.updatePurge`
///   (J:shop/ShopScreen.java:541, 265-278).
/// - **The held relics' polls** on every screen: `overlayMenu.update()` (:2281) calls each
///   relic's `update()` (J:core/OverlayMenu.java:59-63), where Astrolabe, the Bottled relics,
///   Dolly's Mirror and Empty Cage read the selection ([`relics::grid_poll_armed`]). They run
///   after the screen stage of the same pass, so a pick they take (a Bottled relic claimed from
///   a combat reward, its grid closing back to COMBAT_REWARD) is normally gone by the pass's end;
///   an armed poll still makes Q wait for it.
///
/// GRID and CARD_REWARD also run the room's update while `PeekButton.isPeeking` (:2192-2203), a
/// UI toggle neither engine sets (V4); the condition does not apply under GRID itself.
fn grid_selection_consumer_runs(g: &Game) -> bool {
    let stage_runs = matches!(
        g.ui.screen,
        CurrentScreen::None
            | CurrentScreen::NoInteract
            | CurrentScreen::Ftue
            | CurrentScreen::BossReward
            | CurrentScreen::HandSelect
            | CurrentScreen::Shop
    );
    stage_runs || (0..g.player.relics.len()).any(|i| relics::grid_poll_armed(g, i))
}

/// The settle loop (DESIGN §4.11): passes until D ∧ Q; at the decision boundary the pending
/// DEFERRED effects complete (R-FX) and D ∧ Q is evaluated again. Terminal states are returned
/// first and do not pass the boundary (protocol.md §6.3). The decision it returns is counted by
/// `coverage::observe_decision` (feature `coverage`; M1 plan Decision 16).
pub fn run_until_decision(g: &mut Game) -> Decision {
    let d = settle(g);
    coverage::observe_decision(g, &d);
    // Not Java: every draw-pile operation kept the public-knowledge tracker (`crate::know`).
    debug_assert!(
        g.know.draw.check(&g.player.draw).is_ok(),
        "{}",
        g.know.draw.check(&g.player.draw).unwrap_err()
    );
    d
}

fn settle(g: &mut Game) -> Decision {
    let start = g.passes;
    loop {
        if g.error.is_some() {
            // Not Java: a stopped game's step is marked (`crate::world`: the determinizer's own
            // regeneration can stop one world's game, and that world's line is then its own).
            crate::world::mark(g, crate::world::WorldRead::Error);
        }
        if let Some(e) = &g.error {
            return Decision::Error(e.clone());
        }
        if g.player.c.is_dead {
            return Decision::Terminal(Outcome::Death);
        }
        if let Some(o) = g.outcome {
            return Decision::Terminal(o);
        }
        if let Some(kind) = decision_now(g) {
            if vfx::deferred_pending(g) {
                // Not Java: the completions run outside a pass (`crate::world::mark_pass`).
                crate::world::mark_pass(g);
                vfx::complete_deferred(g);
                crate::world::mark_pass(g);
                continue;
            }
            return Decision::of_kind(kind).expect("decision_now is never TERMINAL");
        }
        abstract_dungeon::pass(g);
        if g.passes - start > g.cfg.pass_cap {
            g.error = Some(EngineError::PassCap);
        }
    }
}
