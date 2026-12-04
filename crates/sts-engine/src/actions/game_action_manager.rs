//! Java: com/megacrit/cardcrawl/actions/GameActionManager.java — ported literally
//! (DESIGN §4.5). One [`update`] call is one Java `update()` call.

use std::collections::VecDeque;

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::enable_end_turn_button_action::EnableEndTurnButtonAction;
use crate::actions::common::show_move_name_action::ShowMoveNameAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::trigger_end_of_turn_orbs_action::TriggerEndOfTurnOrbsAction;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::cards::card_queue_item::CardQueueItem;
use crate::cards::{CardRef, abstract_card, card_group};
use crate::characters::abstract_player::{self, get_relic, has_relic};
use crate::creature::{self, Creature, has_power};
use crate::game::Game;
use crate::generated::enums::{CardTarget, Intent, RoomPhase};
use crate::generated::ids::{PowerId, RelicId, StanceId};
use crate::monsters::{self, MonRef, monster_group};
use crate::orbs::OrbCounts;
use crate::powers;
use crate::relics;
use crate::ui::end_turn_button;
use crate::vfx::{self, Effect};

/// `GameActionManager.Phase`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmPhase {
    WaitingOnUser,
    ExecutingActions,
}

impl AmPhase {
    pub const fn java_name(self) -> &'static str {
        match self {
            AmPhase::WaitingOnUser => "WAITING_ON_USER",
            AmPhase::ExecutingActions => "EXECUTING_ACTIONS",
        }
    }
}

/// The action manager's fields (J:actions/GameActionManager.java:41-67); its statics are
/// per-`Game` fields here. `nextCombatActions` has no caller in the jar and is not kept;
/// `turnStartCurrentAction` is written only by `clear()`. The static draw history
/// `DrawCardAction.drawnCards` is kept here too ([`ActionManager::drawn_cards`]), outside the
/// dump (canonical_state.md §10 says why).
#[derive(Debug, PartialEq)]
pub struct ActionManager {
    /// `actions`: `addToTop` = push_front, `addToBottom` = push_back.
    pub actions: VecDeque<Action>,
    /// `preTurnActions`: `addToTurnStart` = push_front.
    pub pre_turn_actions: VecDeque<Action>,
    pub card_queue: VecDeque<CardQueueItem>,
    pub monster_queue: VecDeque<MonRef>,
    pub current: Option<Action>,
    /// `previousAction`: only its class is ever read (the dump).
    pub previous: Option<&'static str>,
    /// Bumped by `clear()`: an action whose `update()` saw a clear is not put back.
    pub clear_epoch: u32,
    pub phase: AmPhase,
    pub has_control: bool,
    pub turn_has_ended: bool,
    pub using_card: bool,
    pub monster_attacks_queued: bool,
    pub cards_played_this_turn: Vec<CardRef>,
    pub cards_played_this_combat: Vec<CardRef>,
    pub last_card: Option<CardRef>,
    /// `orbsChanneledThisCombat` (:48), as a count per orb class (`crate::orbs::OrbCounts`).
    pub orbs_channeled_this_combat: OrbCounts,
    /// `orbsChanneledThisTurn` (:49), likewise; emptied by the start-of-turn block (:373).
    pub orbs_channeled_this_turn: OrbCounts,
    /// `uniqueStancesThisCombat` (:50, a `HashMap<String, Integer>` from a stance's ID to the
    /// times a `ChangeStanceAction` entered it this combat,
    /// J:actions/watcher/ChangeStanceAction.java:50-55), by [`StanceId::index`]: 0 is a key the
    /// map does not hold (a held key's value is at least 1).
    pub unique_stances_this_combat: [i32; StanceId::COUNT],
    /// `mantraGained` (:51; `MantraPower` adds to it, J:powers/watcher/MantraPower.java:24).
    pub mantra_gained: i32,
    // statics
    pub turn: i32,
    pub total_discarded_this_turn: i32,
    pub damage_received_this_turn: i32,
    pub damage_received_this_combat: i32,
    pub hp_loss_this_combat: i32,
    pub player_hp_last_turn: i32,
    pub energy_gained_this_combat: i32,
    /// `DrawCardAction.drawnCards` (J:actions/common/DrawCardAction.java:18), a static of that
    /// class kept here: the cards the last draw action drew (`clearDrawHistory` empties it at the
    /// action's first `update()`, :60-63; each card drawn is added, :113). Its readers are the
    /// follow-ups of Escape Plan's and Scrape's draws (EscapePlanAction, ScrapeFollowUpAction).
    /// Never cleared by `clear()` or a new manager, as a static; not in the dump (S5's evidence,
    /// "The draw history"): its readers' effects verify it. The oracle empties it at each
    /// episode's start (`Runs.resetCombatStatics`), as a new `Game` starts it empty.
    pub drawn_cards: Vec<CardRef>,
}

crate::clone_fields!(ActionManager {
    actions,
    pre_turn_actions,
    card_queue,
    monster_queue,
    current,
    previous,
    clear_epoch,
    phase,
    has_control,
    turn_has_ended,
    using_card,
    monster_attacks_queued,
    cards_played_this_turn,
    cards_played_this_combat,
    last_card,
    orbs_channeled_this_combat,
    orbs_channeled_this_turn,
    unique_stances_this_combat,
    mantra_gained,
    turn,
    total_discarded_this_turn,
    damage_received_this_turn,
    damage_received_this_combat,
    hp_loss_this_combat,
    player_hp_last_turn,
    energy_gained_this_combat,
    drawn_cards,
});

impl Default for ActionManager {
    /// The field initialisers of a fresh `GameActionManager` (:41-67). The queues are reserved
    /// so that the decision path does not allocate (DESIGN §11); `clear()` keeps capacity.
    fn default() -> Self {
        ActionManager {
            actions: VecDeque::with_capacity(32),
            pre_turn_actions: VecDeque::with_capacity(8),
            card_queue: VecDeque::with_capacity(8),
            monster_queue: VecDeque::with_capacity(8),
            current: None,
            previous: None,
            clear_epoch: 0,
            phase: AmPhase::WaitingOnUser,
            has_control: true,
            turn_has_ended: false,
            using_card: false,
            monster_attacks_queued: true,
            cards_played_this_turn: Vec::with_capacity(16),
            // One entry per card played: a long fight (status spam played off, Slime Boss's
            // Slimed) plays a few hundred before it first grows.
            cards_played_this_combat: Vec::with_capacity(256),
            last_card: None,
            orbs_channeled_this_combat: OrbCounts::default(),
            orbs_channeled_this_turn: OrbCounts::default(),
            unique_stances_this_combat: [0; StanceId::COUNT],
            mantra_gained: 0,
            turn: 0,
            total_discarded_this_turn: 0,
            damage_received_this_turn: 0,
            damage_received_this_combat: 0,
            hp_loss_this_combat: 0,
            player_hp_last_turn: 0,
            energy_gained_this_combat: 0,
            // A draw adds at most ten cards (the hand's limit) unless a hook plays one first.
            drawn_cards: Vec::with_capacity(16),
        }
    }
}

impl ActionManager {
    /// Phase `WAITING_ON_USER`, no current action and all four queues empty.
    pub fn fully_idle(&self) -> bool {
        self.phase == AmPhase::WaitingOnUser
            && self.current.is_none()
            && self.actions.is_empty()
            && self.pre_turn_actions.is_empty()
            && self.card_queue.is_empty()
            && self.monster_queue.is_empty()
    }
}

/// `addToBottom(action)` (:81-85): dropped silently outside COMBAT, as in Java.
pub fn add_to_bottom(g: &mut Game, a: Action) {
    if g.room.phase == RoomPhase::Combat {
        g.am.actions.push_back(a);
    }
}

/// `addToTop(action)` (:132-136).
pub fn add_to_top(g: &mut Game, a: Action) {
    if g.room.phase == RoomPhase::Combat {
        g.am.actions.push_front(a);
    }
}

/// `addToTurnStart(action)` (:138-142).
pub fn add_to_turn_start(g: &mut Game, a: Action) {
    if g.room.phase == RoomPhase::Combat {
        g.am.pre_turn_actions.push_front(a);
    }
}

/// `addCardQueueItem(c, inFrontOfQueue)` (:87-97).
pub fn add_card_queue_item(g: &mut Game, c: CardQueueItem, in_front_of_queue: bool) {
    if in_front_of_queue && !g.am.card_queue.is_empty() {
        g.am.card_queue.insert(1, c);
    } else {
        g.am.card_queue.push_back(c);
    }
}

/// `removeFromQueue(c)` (:103-116).
pub fn remove_from_queue(g: &mut Game, c: CardRef) {
    if let Some(i) = g.am.card_queue.iter().position(|q| q.card == Some(c)) {
        g.am.card_queue.remove(i);
    }
}

/// `clearPostCombatActions()` (:118-130).
pub fn clear_post_combat_actions(g: &mut Game) {
    if !g.am.actions.is_empty() {
        crate::cov!(g, crate::coverage::Cov::LastKillBusyQueue);
    }
    g.am.actions.retain(|a| a.survives_post_combat_clear());
}

/// `update()` (:144-168).
pub fn update(g: &mut Game) {
    match g.am.phase {
        AmPhase::WaitingOnUser => get_next_action(g),
        AmPhase::ExecutingActions => {
            if g.am.current.as_ref().is_some_and(|a| !a.is_done()) {
                // Take and put back: nothing but UI code reads `currentAction` in Java. If the
                // body ran `clear()` (which nulls `currentAction`), the action is not put back,
                // which is what Java's state is after the call.
                let mut a = g.am.current.take().expect("checked above");
                let epoch = g.am.clear_epoch;
                a.update(g);
                // DESIGN §4.5: `am.clear()` never runs inside an action's update() (endBattle is
                // reached only from release-point finalisation). The put-back below keeps Java's
                // state if it ever did.
                debug_assert_eq!(
                    g.am.clear_epoch,
                    epoch,
                    "am.clear() inside {}.update() (DESIGN §4.5)",
                    a.class()
                );
                if g.am.clear_epoch == epoch {
                    g.am.current = Some(a);
                }
            } else {
                g.am.previous = g.am.current.take().map(|a| a.class());
                get_next_action(g);
                if g.am.current.is_none() && g.room.phase == RoomPhase::Combat && !g.am.using_card {
                    g.am.phase = AmPhase::WaitingOnUser;
                    card_group::refresh_hand_layout(g);
                    g.am.has_control = false;
                }
                g.am.using_card = false;
            }
        }
    }
}

/// `endTurn()` (:170-174); `resetControllerValues` acts only in controller mode.
pub fn end_turn(g: &mut Game) {
    g.am.turn_has_ended = true;
    g.am.player_hp_last_turn = g.player.c.hp;
}

/// Whether the player's turn is over: the end-of-turn sequence `AbstractRoom.endTurn()` queues
/// has begun (its anonymous action `rooms.AbstractRoom$1` or the `EndTurnAction` it queues is
/// still in `actions`, J:rooms/AbstractRoom.java:435-447), or `turnHasEnded` holds (from
/// `EndTurnAction` through the monster turn to the start-of-turn block, which clears it,
/// J:actions/GameActionManager.java:390; in the turn-1 window `GainEnergyAndEnableControlsAction`
/// clears it before the turn-1 draw, J:actions/common/GainEnergyAndEnableControlsAction.java:35).
/// The predicate of R-FX's end-of-turn draw release (DESIGN §4.7;
/// `DrawCardAction::update`); the oracle's `Pump.beforeAmUpdate` tests the same.
pub fn player_turn_over(g: &Game) -> bool {
    g.am.turn_has_ended
        || g.am
            .actions
            .iter()
            .any(|a| matches!(a, Action::EndTurn(_) | Action::AbstractRoom1(_)))
}

/// `getNextAction()` (:176-409), with R-FX's turn-start release before the call that enters the
/// start-of-turn block (:367).
fn get_next_action(g: &mut Game) {
    // R-FX's turn-start release (DESIGN §4.7; user decision 2026-10-01): when this call would
    // enter the start-of-turn block (every queue empty, the monsters have attacked and the turn
    // has ended: the oracle's `Pump.beforeAmUpdate` test), the DEFERRED effects still pending
    // were created at the end of the player's turn or in the monster turn, which is where Java
    // completes them when they have the time. They complete here, before the block and the
    // turn-start draw it queues (:403); Nilry's Codex's draw-pile copy is the case (its soul's
    // `clearPowers` must not undo the turn-only cost Corruption gives the drawn skill). The
    // release runs before the dispatch below, as the oracle's runs before `am.update()`: an
    // action a completion queues (Ceramic Fish's gold on a Parasite Writhing Mass implanted, then
    // Bloody Idol's heal and its RelicAboveCreatureAction) is dequeued by the `actions` branch
    // first, with the player's block and energy still the old turn's, and the block runs in a
    // later call (the M5 integration's exact Act-2 row divergence). Both sides release at the
    // same point.
    if g.am.actions.is_empty()
        && g.am.pre_turn_actions.is_empty()
        && g.am.card_queue.is_empty()
        && g.am.monster_attacks_queued
        && g.am.monster_queue.is_empty()
        && g.am.turn_has_ended
        && g.room.phase == RoomPhase::Combat
        && !monster_group::are_monsters_basically_dead(g)
        && vfx::deferred_pending(g)
    {
        vfx::complete_deferred(g);
    }
    if !g.am.actions.is_empty() {
        let a = g.am.actions.pop_front().expect("non-empty");
        crate::trace_dequeue!(
            g,
            crate::canonical::dump::dequeue_action_record(g, "actions", &a)
        );
        g.am.current = Some(a);
        g.am.phase = AmPhase::ExecutingActions;
        g.am.has_control = true;
    } else if !g.am.pre_turn_actions.is_empty() {
        let a = g.am.pre_turn_actions.pop_front().expect("non-empty");
        crate::trace_dequeue!(
            g,
            crate::canonical::dump::dequeue_action_record(g, "preTurnActions", &a)
        );
        g.am.current = Some(a);
        g.am.phase = AmPhase::ExecutingActions;
        g.am.has_control = true;
    } else if !g.am.card_queue.is_empty() {
        process_card_queue_head(g);
    } else if !g.am.monster_attacks_queued {
        g.am.monster_attacks_queued = true;
        if !g.room.skip_monster_turn {
            monster_group::queue_monsters(g);
        }
    } else if !g.am.monster_queue.is_empty() {
        let m = *g.am.monster_queue.front().expect("non-empty");
        let (alive, half_dead, intent) = {
            let mo = g.mons.get(m);
            (!mo.is_dead_or_escaped(), mo.c.half_dead, mo.intent)
        };
        if alive || half_dead {
            if intent != Intent::None {
                let a = ShowMoveNameAction::new(m);
                add_to_bottom(g, Action::ShowMoveName(a));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::IntentFlash));
            }
            // :344-357 INTENT_TIP: the tip is pinned seen (O7).
            monsters::take_turn(g, m);
            creature::apply_turn_powers(g, Creature::Monster(m));
        }
        crate::trace_dequeue!(g, crate::canonical::dump::dequeue_monster_record(g, m));
        g.am.monster_queue.pop_front();
        if g.am.monster_queue.is_empty() {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
        }
    } else if g.am.turn_has_ended && !monster_group::are_monsters_basically_dead(g) {
        // The start-of-turn block (:367-408); the turn-start release ran above.
        if !g.room.skip_monster_turn {
            monster_group::apply_end_of_turn_powers(g);
        }
        g.player.cards_played_this_turn = 0;
        g.am.orbs_channeled_this_turn.clear();
        // Careless/ControlledChaos daily mods: not in scope
        abstract_player::apply_start_of_turn_relics(g);
        abstract_player::apply_start_of_turn_pre_draw_cards(g);
        abstract_player::apply_start_of_turn_cards(g);
        creature::apply_start_of_turn_powers(g, Creature::Player);
        abstract_player::apply_start_of_turn_orbs(g);
        g.am.turn += 1;
        g.room.skip_monster_turn = false;
        g.am.turn_has_ended = false;
        g.am.total_discarded_this_turn = 0;
        g.am.cards_played_this_turn.clear();
        g.am.damage_received_this_turn = 0;
        if !has_power(g, Creature::Player, PowerId::Barricade)
            && !has_power(g, Creature::Player, PowerId::Blur)
        {
            if !has_relic(g, RelicId::Calipers) {
                creature::lose_block_all(g, Creature::Player);
            } else {
                creature::lose_block(g, Creature::Player, 15, false);
            }
        }
        if !g.room.is_battle_over {
            let n = g.player.game_hand_size;
            let a = DrawCardAction::new(g, None, n, true);
            add_to_bottom(g, Action::DrawCard(a));
            abstract_player::apply_start_of_turn_post_draw_relics(g);
            creature::apply_start_of_turn_post_draw_powers(g, Creature::Player);
            add_to_bottom(
                g,
                Action::EnableEndTurnButton(EnableEndTurnButtonAction::new()),
            );
        }
    }
}

/// The card-queue branch of `getNextAction()` (:185-330).
fn process_card_queue_head(g: &mut Game) {
    g.am.using_card = true;
    let c = g.am.card_queue[0].card;
    match c {
        None => call_end_of_turn_actions(g),
        Some(c) if g.am.last_card == Some(c) => {
            g.am.last_card = None;
        }
        Some(_) => {}
    }
    if g.am.card_queue.len() == 1 && g.am.card_queue[0].is_end_turn_auto_play {
        // player.getRelic("Unceasing Top"): the first one
        if let Some(top) = get_relic(g, RelicId::UnceasingTop) {
            relics::disable_until_turn_ends(g, top);
        }
    }
    let mut can_play_card = false;
    if let Some(c) = c {
        g.cards[c].is_in_autoplay = g.am.card_queue[0].autoplay_card;
    }
    if c.is_some() && g.am.card_queue[0].random_target {
        let m = monster_group::get_random_monster_card_random(g, None, true);
        g.am.card_queue[0].monster = m;
    }
    let item = g.am.card_queue[0];
    let cannot = match item.card {
        None => true,
        Some(card) => {
            !abstract_card::can_use(g, card, item.monster) && !g.cards[card].dont_trigger_on_use
        }
    };
    if cannot {
        if let Some(c) = c {
            remove_from_limbo_with_exhaust_effect(g, c);
            // ThoughtBubble(cantUseMessage): cosmetic
        }
    } else {
        can_play_card = true;
        let card = item.card.expect("checked above");
        if abstract_card::free_to_play(g, card) {
            g.cards[card].free_to_play_once = true;
        }
        g.cards[card].energy_on_use = item.energy_on_use;
        if g.cards[card].is_in_autoplay {
            g.cards[card].ignore_energy_on_use = true;
        } else {
            g.cards[card].ignore_energy_on_use = item.ignore_energy_total;
        }
        if !g.cards[card].dont_trigger_on_use {
            let m = item.monster;
            let mut i = 0;
            while i < g.player.c.powers.len() {
                let cme_len = g.player.c.powers.len();
                let p = g.player.c.powers[i];
                powers::on_play_card(g, p, card, m);
                i += 1;
                crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
            }
            let mut mi = 0;
            while let Some(mr) = g.mons.ref_at(mi) {
                let cme_len = g.mons.list.len();
                mi += 1;
                let me = Creature::Monster(mr);
                let mut i = 0;
                while i < g.core(me).powers.len() {
                    let cme_len = g.core(me).powers.len();
                    let p = g.core(me).powers[i];
                    powers::on_play_card(g, p, card, m);
                    i += 1;
                    crate::cme_guard!(cme_len, g.core(me).powers.len(), i);
                }
                crate::cme_guard!(cme_len, g.mons.list.len(), mi);
            }
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_play_card(g, i, card, m);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
            // :255 `player.stance.onPlayCard(card)`, after the relics' and before the piles'
            // cards (no stance class overrides it; NeutralStance's is the empty base body).
            crate::stances::on_play_card(g, g.player.stance.id(), card);
            // :257-259 blights: none
            for pile in [
                card_group::Pile::Hand,
                card_group::Pile::Discard,
                card_group::Pile::Draw,
            ] {
                let mut i = 0;
                while i < card_group::pile(g, pile).len() {
                    let cme_len = card_group::pile(g, pile).len();
                    let other = card_group::pile(g, pile)[i];
                    abstract_card::on_play_card(g, other, card, m);
                    i += 1;
                    crate::cme_guard!(cme_len, card_group::pile(g, pile).len(), i);
                }
            }
            g.player.cards_played_this_turn += 1;
            g.am.cards_played_this_turn.push(card);
            g.am.cards_played_this_combat.push(card);
            g.tally.cards_played += 1; // not Java: game::Tally
        }
        // :278-297 achievements (INFINITY, combo, NINJA): not modelled
        let item = g.am.card_queue[0];
        let dead_target = item
            .monster
            .is_none_or(|m| g.mons.get(m).is_dead_or_escaped());
        if g.cards[card].target == CardTarget::Enemy && dead_target {
            g.tally.fizzles += 1; // not Java: game::Tally
            remove_from_limbo_with_exhaust_effect(g, card);
            if item.monster.is_none() {
                // drawScale/angle/current_x/y: layout
                vfx::add_to_effect_list(g, Effect::ExhaustCard { c: card });
            }
        } else {
            abstract_player::use_card(g, card, item.monster, item.energy_on_use);
        }
    }
    crate::trace_dequeue!(
        g,
        crate::canonical::dump::dequeue_card_record(g, &g.am.card_queue[0])
    );
    g.am.card_queue.pop_front();
    if !can_play_card
        && let Some(c) = c
        && g.cards[c].is_in_autoplay
    {
        g.cards[c].dont_trigger_on_use = true;
        let a = UseCardAction::new(g, c, None);
        add_to_bottom(g, Action::UseCard(a));
    }
}

/// The limbo iterations of `getNextAction` (:213-222, :302-311): each limbo entry `== c` gets an
/// `ExhaustCardEffect` and is removed.
fn remove_from_limbo_with_exhaust_effect(g: &mut Game, c: CardRef) {
    let mut i = 0;
    while i < g.player.limbo.len() {
        if g.player.limbo[i] == c {
            // fadingOut: not modelled (DESIGN §2.2)
            vfx::add_to_effect_list(g, Effect::ExhaustCard { c });
            g.player.limbo.remove(i);
        } else {
            i += 1;
        }
    }
}

/// `callEndOfTurnActions()` (:411-421).
fn call_end_of_turn_actions(g: &mut Game) {
    // AbstractRoom.applyEndOfTurnRelics (J:rooms/AbstractRoom.java:611-619)
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::on_player_end_turn(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    // AbstractRoom.applyEndOfTurnPreCardPowers (J:rooms/AbstractRoom.java:621-625)
    let mut i = 0;
    while i < g.player.c.powers.len() {
        let cme_len = g.player.c.powers.len();
        let p = g.player.c.powers[i];
        powers::at_end_of_turn_pre_end_turn_cards(g, p, true);
        i += 1;
        crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
    }
    add_to_bottom(
        g,
        Action::TriggerEndOfTurnOrbs(TriggerEndOfTurnOrbsAction::new()),
    );
    let mut i = 0;
    while i < g.player.hand.len() {
        let cme_len = g.player.hand.len();
        let c = g.player.hand[i];
        abstract_card::trigger_on_end_of_turn_for_playing_card(g, c);
        i += 1;
        crate::cme_guard!(cme_len, g.player.hand.len(), i);
    }
    // :420 `player.stance.onEndOfTurn()` (no stance class overrides it).
    crate::stances::on_end_of_turn(g, g.player.stance.id());
}

/// `callEndTurnEarlySequence()` (:423-440): Time Warp's early end of the player's turn
/// (J:powers/TimeWarpPower.java:50). Every autoplay item of the card queue (an enhanced-for whose
/// body only queues) gets its card's `dontTriggerOnUseCard` set and a bare `UseCardAction(card)`
/// at the bottom (the card's `use()` never runs, and the action's constructor and `update()`
/// skip the hooks); the card queue is cleared; every limbo card gets an ExhaustCardEffect (as
/// `AbstractMonster.die` does) and limbo is cleared; `releaseCard()`; then
/// `endTurnButton.disable(true)`: the end-of-turn marker and `endTurnQueued`.
pub fn call_end_turn_early_sequence(g: &mut Game) {
    let mut i = 0;
    while i < g.am.card_queue.len() {
        let cme_len = g.am.card_queue.len();
        let item = g.am.card_queue[i];
        if item.autoplay_card {
            let c = item.card.expect("an autoplay queue item holds its card");
            g.cards[c].dont_trigger_on_use = true;
            let a = UseCardAction::new(g, c, None);
            add_to_bottom(g, Action::UseCard(a));
        }
        i += 1;
        crate::cme_guard!(cme_len, g.am.card_queue.len(), i);
    }
    g.am.card_queue.clear();
    // A for-each over limbo: the body changes only the effect list.
    let mut i = 0;
    while i < g.player.limbo.len() {
        let cme_len = g.player.limbo.len();
        let c = g.player.limbo[i];
        vfx::add_to_effect_list(g, Effect::ExhaustCard { c });
        i += 1;
        crate::cme_guard!(cme_len, g.player.limbo.len(), i);
    }
    g.player.limbo.clear();
    abstract_player::release_card(g);
    end_turn_button::disable_turn(g, true);
}

/// `cleanCardQueue()` (:442-455).
pub fn clean_card_queue(g: &mut Game) {
    let hand = &g.player.hand;
    g.am.card_queue
        .retain(|e| !e.card.is_some_and(|c| hand.contains(&c)));
    // limbo cards' fadingOut: not modelled
}

/// `new GameActionManager()` (:41-60), as every dungeon constructor builds one
/// (J:dungeons/AbstractDungeon.java:252, 296): the instance fields at their initialisers, the
/// queues and lists empty (their buffers kept: DESIGN §11). The statics (`turn`,
/// `totalDiscardedThisTurn`, `damageReceivedThisTurn`, `damageReceivedThisCombat`,
/// `hpLossThisCombat`, `playerHpLastTurn`, `energyGainedThisCombat`, :61-67) are not the
/// instance's and keep their values. `clear_epoch` is not Java (no action is running here).
pub fn new_instance(g: &mut Game) {
    let am = &mut g.am;
    am.actions.clear();
    am.pre_turn_actions.clear();
    am.card_queue.clear();
    am.monster_queue.clear();
    am.cards_played_this_turn.clear();
    am.cards_played_this_combat.clear();
    am.orbs_channeled_this_combat.clear();
    am.orbs_channeled_this_turn.clear();
    am.unique_stances_this_combat = [0; StanceId::COUNT];
    am.mantra_gained = 0;
    am.current = None;
    am.previous = None;
    am.last_card = None;
    am.phase = AmPhase::WaitingOnUser;
    am.has_control = true;
    am.turn_has_ended = false;
    am.using_card = false;
    am.monster_attacks_queued = true;
}

/// `isEmpty()` (:457-459): only `actions`.
pub fn is_empty(g: &Game) -> bool {
    g.am.actions.is_empty()
}

/// `clear()` (:465-486).
pub fn clear(g: &mut Game) {
    let am = &mut g.am;
    am.actions.clear();
    am.pre_turn_actions.clear();
    am.current = None;
    am.previous = None;
    am.cards_played_this_combat.clear();
    am.cards_played_this_turn.clear();
    am.orbs_channeled_this_combat.clear();
    am.orbs_channeled_this_turn.clear();
    am.unique_stances_this_combat = [0; StanceId::COUNT];
    am.card_queue.clear();
    am.energy_gained_this_combat = 0;
    am.mantra_gained = 0;
    am.damage_received_this_combat = 0;
    am.damage_received_this_turn = 0;
    am.hp_loss_this_combat = 0;
    am.turn_has_ended = false;
    am.turn = 1;
    am.phase = AmPhase::WaitingOnUser;
    am.total_discarded_this_turn = 0;
    am.clear_epoch = am.clear_epoch.wrapping_add(1);
}

/// `incrementDiscard(endOfTurn)` (:488-497).
pub fn increment_discard(g: &mut Game, end_of_turn: bool) {
    g.am.total_discarded_this_turn += 1;
    if !g.am.turn_has_ended && !end_of_turn {
        // player.updateCardsOnDiscard (J:characters/AbstractPlayer.java:1760-1772)
        for pile in [
            card_group::Pile::Hand,
            card_group::Pile::Discard,
            card_group::Pile::Draw,
        ] {
            let mut i = 0;
            while i < card_group::pile(g, pile).len() {
                let cme_len = card_group::pile(g, pile).len();
                let c = card_group::pile(g, pile)[i];
                abstract_card::did_discard(g, c);
                i += 1;
                crate::cme_guard!(cme_len, card_group::pile(g, pile).len(), i);
            }
        }
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_manual_discard(g, i);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
}

/// `updateEnergyGain(energyGain)` (:499-501). A Java `int` sum that wraps: every turn adds
/// `energyMaster`, and the protocol accepts any `energy_master >= 0` (i32::MAX overflows on turn 2).
pub fn update_energy_gain(g: &mut Game, energy_gain: i32) {
    g.am.energy_gained_this_combat = g.am.energy_gained_this_combat.wrapping_add(energy_gain);
}
