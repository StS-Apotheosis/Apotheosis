//! Java: com/megacrit/cardcrawl/vfx/AbstractGameEffect.java and the four effect lists of
//! com/megacrit/cardcrawl/dungeons/AbstractDungeon.java (`topLevelEffects`, `effectList`,
//! `effectsQueue`, `topLevelEffectsQueue`) — logic effects only, classified by when their logic
//! runs (DESIGN §4.7): CTOR (run at the call site, never stored), IMMEDIATE (first effects-stage
//! visit), DEFERRED (R-FX: the next decision boundary, or, if one comes first, a draw after the
//! player's turn is over or the start of the player's next turn, before its draw) and PROCESS
//! (rest sites). Cosmetic effects are not modelled.

pub mod battle_start_effect;
pub mod campfire;
pub mod card_manip;
pub mod fast_card_obtain_effect;
pub mod obtain_key_effect;
pub mod obtain_potion_effect;
pub mod player_turn_effect;

use crate::canonical::fields::{FieldDecl, FieldType, Timing};
use crate::cards::{CardRef, soul_group};
use crate::characters::abstract_player::{get_relic, has_relic};
use crate::cov;
use crate::coverage::Cov;
use crate::game::Game;
use crate::generated::enums::CardColor;
use crate::generated::ids::{PotionId, RelicId};
use crate::relics;

/// A stored logic effect: the DEFERRED card and intent effects of combat, the two obtain
/// effects of the card rewards, events and shops (IMMEDIATE `FastCardObtainEffect`, DEFERRED
/// `ShowCardAndObtainEffect`), Entropic Brew's IMMEDIATE `ObtainPotionEffect` out of combat and
/// the rest site's PROCESS effects (`campfire`; their `duration`
/// is the float's bits, exact Java arithmetic and `Eq`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// `vfx.combat.BattleStartEffect`: turn-1 `showIntent` (DEFERRED).
    BattleStart,
    /// `vfx.cardManip.ExhaustCardEffect`: `c.resetAttributes()` on completion (DEFERRED).
    ExhaustCard { c: CardRef },
    /// `vfx.cardManip.ShowCardAndAddToDiscardEffect`: the card went to the discard pile at
    /// construction; `souls.discard(card, true)` on completion (DEFERRED).
    ShowCardAndAddToDiscard { card: CardRef },
    /// `vfx.cardManip.ShowCardAndAddToDrawPileEffect`: a card went to the draw pile at
    /// construction; `souls.onToDeck(card, randomSpot, true)` on completion (DEFERRED).
    ShowCardAndAddToDrawPile {
        card: CardRef,
        random_spot: bool,
        card_offset: bool,
    },
    /// `vfx.FastCardObtainEffect`: a card reward pick, a shop purchase, a grid pick; on
    /// completion `onObtainCard`, `souls.obtain` (the master deck), `onMasterDeckChange`
    /// (IMMEDIATE: its first effects-stage visit). `done` is `isDone` at construction: an
    /// Omamori-negated curse (`obtain_effect_ctor`), which its first visit removes without
    /// completing (`update()` checks `!isDone`, J:vfx/FastCardObtainEffect.java:32).
    FastCardObtain { card: CardRef, done: bool },
    /// `vfx.cardManip.ShowCardAndObtainEffect`: an event's or Neow's card; the same completion
    /// (DEFERRED). `converge` is the constructor's `convergeCards`, written only on the
    /// Omamori-negated path (javap: the one `putfield converge` sits in that branch), so it is
    /// false on every effect that is not `done`. `done` is `isDone` at construction (the negated
    /// curse): R-FX never releases it (O12 holds and releases only effects that are not done)
    /// and its first effects-stage visit removes it without completing (below).
    ShowCardAndObtain {
        card: CardRef,
        converge: bool,
        done: bool,
    },
    /// `vfx.ObtainPotionEffect`: Entropic Brew drunk outside combat; on completion
    /// `obtainPotion` unless Sozu (IMMEDIATE). `potion` is the new potion object's class.
    ObtainPotion { potion: PotionId },
    /// `vfx.campfire.CampfireSleepEffect` (PROCESS): `duration`, `hasHealed`, `healAmount`.
    CampfireSleep {
        duration: u32,
        has_healed: bool,
        heal_amount: i32,
    },
    /// `vfx.campfire.CampfireSmithEffect` (PROCESS): `duration`, `openedScreen`.
    CampfireSmith { duration: u32, opened_screen: bool },
    /// `vfx.campfire.CampfireTokeEffect` (PROCESS): `duration`, `openedScreen`.
    CampfireToke { duration: u32, opened_screen: bool },
    /// `vfx.campfire.CampfireLiftEffect` (PROCESS): `duration`, `hasTrained`.
    CampfireLift { duration: u32, has_trained: bool },
    /// `vfx.campfire.CampfireDigEffect` (PROCESS): `duration`, `hasDug`.
    CampfireDig { duration: u32, has_dug: bool },
    /// `vfx.campfire.CampfireRecallEffect` (PROCESS, the final act's Recall): `duration`,
    /// `hasRecalled`.
    CampfireRecall { duration: u32, has_recalled: bool },
    /// `vfx.ObtainKeyEffect` (PROCESS, the final act's keys): `duration`, `keyColor`.
    ObtainKey {
        duration: u32,
        key: obtain_key_effect::KeyColor,
    },
}

impl Effect {
    pub fn java_class(self) -> &'static str {
        match self {
            Effect::BattleStart => "vfx.combat.BattleStartEffect",
            Effect::ExhaustCard { .. } => "vfx.cardManip.ExhaustCardEffect",
            Effect::ShowCardAndAddToDiscard { .. } => "vfx.cardManip.ShowCardAndAddToDiscardEffect",
            Effect::ShowCardAndAddToDrawPile { .. } => {
                "vfx.cardManip.ShowCardAndAddToDrawPileEffect"
            }
            Effect::FastCardObtain { .. } => "vfx.FastCardObtainEffect",
            Effect::ShowCardAndObtain { .. } => "vfx.cardManip.ShowCardAndObtainEffect",
            Effect::ObtainPotion { .. } => "vfx.ObtainPotionEffect",
            Effect::CampfireSleep { .. } => "vfx.campfire.CampfireSleepEffect",
            Effect::CampfireSmith { .. } => "vfx.campfire.CampfireSmithEffect",
            Effect::CampfireToke { .. } => "vfx.campfire.CampfireTokeEffect",
            Effect::CampfireLift { .. } => "vfx.campfire.CampfireLiftEffect",
            Effect::CampfireDig { .. } => "vfx.campfire.CampfireDigEffect",
            Effect::CampfireRecall { .. } => "vfx.campfire.CampfireRecallEffect",
            Effect::ObtainKey { .. } => "vfx.ObtainKeyEffect",
        }
    }

    pub fn timing(self) -> Timing {
        match self {
            Effect::BattleStart
            | Effect::ExhaustCard { .. }
            | Effect::ShowCardAndAddToDiscard { .. }
            | Effect::ShowCardAndAddToDrawPile { .. }
            | Effect::ShowCardAndObtain { .. } => Timing::Deferred,
            Effect::FastCardObtain { .. } | Effect::ObtainPotion { .. } => Timing::Immediate,
            Effect::CampfireSleep { .. }
            | Effect::CampfireSmith { .. }
            | Effect::CampfireToke { .. }
            | Effect::CampfireLift { .. }
            | Effect::CampfireDig { .. }
            | Effect::CampfireRecall { .. }
            | Effect::ObtainKey { .. } => Timing::Process,
        }
    }

    /// Whether this is a Smith or Toke effect waiting on its own grid: exempt from Q while the
    /// grid is up (DESIGN §4.11 item 2; the oracle's `Settle.blocker`).
    pub fn waits_on_grid(self) -> bool {
        matches!(
            self,
            Effect::CampfireSmith { .. } | Effect::CampfireToke { .. }
        )
    }

    /// `isDone` before the effect's first `update()`: true only for an obtain effect whose
    /// constructor negated a curse under Omamori (J:vfx/FastCardObtainEffect.java:16-20;
    /// J:vfx/cardManip/ShowCardAndObtainEffect.java:24-29). Such an effect still sits in the list
    /// it was added to until the effects stage's next visit of that list removes it, so a
    /// decision can be reached first (a relic poll in the overlay stage, after the effects stage:
    /// Dolly's Mirror; a queue: Astrolabe, Transmogrifier). It is not state: the canonical dump
    /// skips it and the card only it holds (canonical_state.md §11), since Java's frames remove
    /// it at moments the pass model does not count (the boss chest's Proceed pop-out).
    pub fn is_done(self) -> bool {
        match self {
            Effect::FastCardObtain { done, .. } | Effect::ShowCardAndObtain { done, .. } => done,
            _ => false,
        }
    }

    /// The card this effect holds, if any (a holder until it completes, DESIGN §2.2).
    pub fn card(self) -> Option<CardRef> {
        match self {
            Effect::ExhaustCard { c } => Some(c),
            Effect::ShowCardAndAddToDiscard { card } => Some(card),
            Effect::ShowCardAndAddToDrawPile { card, .. } => Some(card),
            Effect::FastCardObtain { card, .. } => Some(card),
            Effect::ShowCardAndObtain { card, .. } => Some(card),
            Effect::BattleStart
            | Effect::ObtainPotion { .. }
            | Effect::CampfireSleep { .. }
            | Effect::CampfireSmith { .. }
            | Effect::CampfireToke { .. }
            | Effect::CampfireLift { .. }
            | Effect::CampfireDig { .. }
            | Effect::CampfireRecall { .. }
            | Effect::ObtainKey { .. } => None,
        }
    }
}

/// `(class, timing, fields)` of every logic-effect class the engine knows, for
/// `canonical_fields.json` (CTOR classes are listed so the oracle knows not to dump them).
pub fn class_decls() -> Vec<(&'static str, Timing, &'static [FieldDecl])> {
    const EXHAUST_FIELDS: &[FieldDecl] = &[FieldDecl::new("c", FieldType::Card)];
    const SHOW_CARD_FIELDS: &[FieldDecl] = &[FieldDecl::new("card", FieldType::Card)];
    const DRAW_PILE_FIELDS: &[FieldDecl] = &[
        FieldDecl::new("card", FieldType::Card),
        FieldDecl::new("randomSpot", FieldType::Bool),
        FieldDecl::new("cardOffset", FieldType::Bool),
    ];
    // The class's own fields (:19, :21). `AbstractGameEffect.isDone` is not declared: an
    // Omamori-negated obtain is created done (J:vfx/cardManip/ShowCardAndObtainEffect.java:24-29)
    // and stays in its list until the list's next visit, but neither side dumps a done effect
    // (canonical_state.md §11), so every record has `isDone` false.
    const OBTAIN_FIELDS: &[FieldDecl] = &[
        FieldDecl::new("card", FieldType::Card),
        FieldDecl::new("converge", FieldType::Bool),
    ];
    // J:vfx/ObtainPotionEffect.java:8 (its one field).
    const OBTAIN_POTION_FIELDS: &[FieldDecl] = &[FieldDecl::new("potion", FieldType::Potion)];
    // The rest site's PROCESS effects (J:vfx/campfire/*.java): `AbstractGameEffect.duration`
    // (the countdown each `update()` ticks) and the class's own flags, in class-file order
    // (`CampfireSleepEffect` :27-28, `CampfireSmithEffect` :25, `CampfireTokeEffect` :24,
    // `CampfireLiftEffect` :19, `CampfireDigEffect` :18). The Smith's and Toke's effects stay in
    // `effects.list` while their grid is up, so a GRID decision at a campfire dumps them.
    const CAMPFIRE_SLEEP_FIELDS: &[FieldDecl] = &[
        FieldDecl::countdown("duration", FieldType::Float),
        FieldDecl::new("hasHealed", FieldType::Bool),
        FieldDecl::new("healAmount", FieldType::Int),
    ];
    const CAMPFIRE_SCREEN_FIELDS: &[FieldDecl] = &[
        FieldDecl::countdown("duration", FieldType::Float),
        FieldDecl::new("openedScreen", FieldType::Bool),
    ];
    const CAMPFIRE_LIFT_FIELDS: &[FieldDecl] = &[
        FieldDecl::countdown("duration", FieldType::Float),
        FieldDecl::new("hasTrained", FieldType::Bool),
    ];
    const CAMPFIRE_DIG_FIELDS: &[FieldDecl] = &[
        FieldDecl::countdown("duration", FieldType::Float),
        FieldDecl::new("hasDug", FieldType::Bool),
    ];
    // The final act's two PROCESS effects (J:vfx/campfire/CampfireRecallEffect.java:17-18,
    // J:vfx/ObtainKeyEffect.java:13-16): Q waits for both, so a decision never dumps them.
    const CAMPFIRE_RECALL_FIELDS: &[FieldDecl] = &[
        FieldDecl::countdown("duration", FieldType::Float),
        FieldDecl::new("hasRecalled", FieldType::Bool),
    ];
    const OBTAIN_KEY_FIELDS: &[FieldDecl] = &[
        FieldDecl::countdown("duration", FieldType::Float),
        FieldDecl::new("keyColor", FieldType::Enum),
    ];
    vec![
        ("vfx.PlayerTurnEffect", Timing::Ctor, &[]),
        (
            "vfx.cardManip.ShowCardAndAddToHandEffect",
            Timing::Ctor,
            &[],
        ),
        ("vfx.combat.BattleStartEffect", Timing::Deferred, &[]),
        (
            "vfx.cardManip.ExhaustCardEffect",
            Timing::Deferred,
            EXHAUST_FIELDS,
        ),
        (
            "vfx.cardManip.ShowCardAndAddToDiscardEffect",
            Timing::Deferred,
            SHOW_CARD_FIELDS,
        ),
        (
            "vfx.cardManip.ShowCardAndAddToDrawPileEffect",
            Timing::Deferred,
            DRAW_PILE_FIELDS,
        ),
        (
            "vfx.FastCardObtainEffect",
            Timing::Immediate,
            SHOW_CARD_FIELDS,
        ),
        (
            "vfx.cardManip.ShowCardAndObtainEffect",
            Timing::Deferred,
            OBTAIN_FIELDS,
        ),
        (
            "vfx.ObtainPotionEffect",
            Timing::Immediate,
            OBTAIN_POTION_FIELDS,
        ),
        (
            "vfx.campfire.CampfireSleepEffect",
            Timing::Process,
            CAMPFIRE_SLEEP_FIELDS,
        ),
        (
            "vfx.campfire.CampfireSmithEffect",
            Timing::Process,
            CAMPFIRE_SCREEN_FIELDS,
        ),
        (
            "vfx.campfire.CampfireTokeEffect",
            Timing::Process,
            CAMPFIRE_SCREEN_FIELDS,
        ),
        (
            "vfx.campfire.CampfireLiftEffect",
            Timing::Process,
            CAMPFIRE_LIFT_FIELDS,
        ),
        (
            "vfx.campfire.CampfireDigEffect",
            Timing::Process,
            CAMPFIRE_DIG_FIELDS,
        ),
        (
            "vfx.campfire.CampfireRecallEffect",
            Timing::Process,
            CAMPFIRE_RECALL_FIELDS,
        ),
        ("vfx.ObtainKeyEffect", Timing::Process, OBTAIN_KEY_FIELDS),
    ]
}

/// The constructors' shared head of `FastCardObtainEffect` (J:vfx/FastCardObtainEffect.java:
/// 16-23) and `ShowCardAndObtainEffect` (J:vfx/cardManip/ShowCardAndObtainEffect.java:23-33): a
/// CURSE while Omamori is held with a non-zero counter is negated (`Omamori.use()`; the effect is
/// created done: `true` here). The constructor does not return there (javap): `CardHelper.obtain
/// (cardID, rarity, color)` (metrics: `obtainedCards`, `markCardAsSeen`), the card, a fresh
/// `duration` and the card's position (display) follow on both paths, and the caller adds the
/// effect to its list either way; the effects stage removes a done one at its next visit without
/// completing it ([`update_lists`]).
pub(crate) fn obtain_effect_ctor(g: &mut Game, card: CardRef) -> bool {
    if g.cards[card].def().color == CardColor::Curse
        && has_relic(g, RelicId::Omamori)
        && g.player.relics[get_relic(g, RelicId::Omamori).expect("hasRelic")].counter != 0
    {
        let i = get_relic(g, RelicId::Omamori).expect("hasRelic");
        relics::use_(g, i);
        return true;
    }
    // CardHelper.obtain(card.cardID, card.rarity, card.color): metrics and profile
    false
}

/// The completion both obtain effects share (J:vfx/FastCardObtainEffect.java:33-45;
/// J:vfx/cardManip/ShowCardAndObtainEffect.java:91-104): every relic's `onObtainCard(card)`,
/// `isDone = true`, `card.shrink()` (display), `souls.obtain(card, true)` (the master deck), then
/// every relic's `onMasterDeckChange()`.
pub(crate) fn obtain_effect_completion(g: &mut Game, card: CardRef) {
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::on_obtain_card(g, i, card);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
    // isDone = true; card.shrink(): display
    soul_group::obtain(g, card, true);
    let mut i = 0;
    while i < g.player.relics.len() {
        let cme_len = g.player.relics.len();
        relics::on_master_deck_change(g, i);
        i += 1;
        crate::cme_guard!(cme_len, g.player.relics.len(), i);
    }
}

/// The four lists, each in list order.
#[derive(Debug, PartialEq, Eq)]
pub struct EffectLists {
    pub top_level: Vec<Effect>,
    pub list: Vec<Effect>,
    pub queue: Vec<Effect>,
    pub top_level_queue: Vec<Effect>,
}

crate::clone_fields!(EffectLists {
    top_level,
    list,
    queue,
    top_level_queue,
});

impl Default for EffectLists {
    /// Empty lists with capacity (no allocation on the decision path, DESIGN §11): room for the
    /// DEFERRED card effects that wait for one release (R-FX), such as a monster turn's statuses
    /// (three Sentries' Dazed, Hexaghost's Burns) or a status-spam hand exhausted at the end of
    /// the turn.
    fn default() -> Self {
        EffectLists {
            top_level: Vec::with_capacity(EFFECTS_RESERVE),
            list: Vec::with_capacity(EFFECTS_RESERVE),
            queue: Vec::with_capacity(EFFECTS_RESERVE),
            top_level_queue: Vec::with_capacity(EFFECTS_RESERVE),
        }
    }
}

/// The capacity each effect list (and `Game::scratch.effects`, which holds the effects of one
/// release) is built with.
pub const EFFECTS_RESERVE: usize = 32;

impl EffectLists {
    pub fn clear(&mut self) {
        self.top_level.clear();
        self.list.clear();
        self.queue.clear();
        self.top_level_queue.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.top_level.is_empty()
            && self.list.is_empty()
            && self.queue.is_empty()
            && self.top_level_queue.is_empty()
    }
}

/// `AbstractDungeon.topLevelEffects.add(e)`.
pub fn add_to_top_level(g: &mut Game, e: Effect) {
    g.fx.top_level.push(e);
}

/// `AbstractDungeon.effectList.add(e)`.
pub fn add_to_effect_list(g: &mut Game, e: Effect) {
    g.fx.list.push(e);
}

/// `AbstractDungeon.effectsQueue.add(e)`: moved to `effectList` at the end of this pass's
/// effects stage ([`update_lists`]).
pub fn add_to_effects_queue(g: &mut Game, e: Effect) {
    g.fx.queue.push(e);
}

/// The effects stage of a pass (J:dungeons/AbstractDungeon.java:2240-2279): `topLevelEffects`,
/// then `effectList`, each visited in order (`e.update()`, the done ones removed): an effect
/// created done leaves without completing, IMMEDIATE effects complete on their first visit,
/// PROCESS effects (the campfire's) run one literal `update()` at `TICK`; DEFERRED effects wait
/// for R-FX's release. Then `effectsQueue` moves to `effectList` and `topLevelEffectsQueue` to
/// `topLevelEffects`.
pub fn update_lists(g: &mut Game) {
    // Java iterates each list with an iterator (a CME if an update added to the same list; none
    // does: the campfire effects add only to effectsQueue and topLevelEffects, cosmetics).
    visit(g, Which::TopLevel);
    visit(g, Which::List);
    // Moved element by element; the queues keep their capacity (no allocation per pass).
    let fx = &mut g.fx;
    fx.list.extend_from_slice(&fx.queue);
    fx.queue.clear();
    fx.top_level.extend_from_slice(&fx.top_level_queue);
    fx.top_level_queue.clear();
}

#[derive(Clone, Copy)]
enum Which {
    TopLevel,
    List,
}

fn list_mut(g: &mut Game, which: Which) -> &mut Vec<Effect> {
    match which {
        Which::TopLevel => &mut g.fx.top_level,
        Which::List => &mut g.fx.list,
    }
}

/// One list's visit: Java's `e.update(); if (e.isDone) i.remove()` over an iterator, where an
/// effect created done (an Omamori-negated obtain, [`Effect::is_done`]) is removed with no logic
/// (`FastCardObtainEffect.update()` checks `!isDone`, J:vfx/FastCardObtainEffect.java:32;
/// `ShowCardAndObtainEffect.update()` counts its fresh 0.5 s, or 2 s without FAST_MODE, down
/// once, and one harness tick never takes it below 0, J:vfx/cardManip/ShowCardAndObtainEffect.
/// java:34-38, 91-93), an IMMEDIATE effect's first `update()` completes it (the completion runs
/// after the removal: Java's order is the reverse, but a completion that touched the list being
/// iterated would throw a `ConcurrentModificationException` there; `cme_guard!` checks that none
/// does) and a PROCESS effect runs one literal `update()` (DEFERRED ones are skipped: R-FX).
fn visit(g: &mut Game, which: Which) {
    let mut i = 0;
    while i < list_mut(g, which).len() {
        let mut e = list_mut(g, which)[i];
        if e.is_done() {
            list_mut(g, which).remove(i);
            continue;
        }
        match e.timing() {
            Timing::Immediate => {
                list_mut(g, which).remove(i);
                let cme_len = list_mut(g, which).len();
                complete_immediate(g, e);
                crate::cme_guard!(cme_len, list_mut(g, which).len(), i);
            }
            Timing::Process => {
                let done = match &mut e {
                    Effect::ObtainKey { duration, key } => {
                        obtain_key_effect::update(g, duration, *key)
                    }
                    _ => campfire::update(g, &mut e),
                };
                if done {
                    list_mut(g, which).remove(i);
                } else {
                    list_mut(g, which)[i] = e;
                    i += 1;
                }
            }
            Timing::Deferred | Timing::Ctor => i += 1,
        }
    }
}

/// The completion logic of one IMMEDIATE effect, at its first effects-stage visit.
fn complete_immediate(g: &mut Game, e: Effect) {
    match e {
        Effect::FastCardObtain { card, .. } => fast_card_obtain_effect::complete(g, card),
        Effect::ObtainPotion { potion } => obtain_potion_effect::complete(g, potion),
        _ => unreachable!("{e:?} is not IMMEDIATE"),
    }
}

/// Whether an IMMEDIATE or PROCESS logic effect is in any list (Q item 2), except a PROCESS
/// effect waiting for the current screen's input (CampfireSmith or CampfireToke on its grid,
/// DESIGN §4.11; the oracle's `Settle.blocker`). A done IMMEDIATE effect (an Omamori-negated
/// `FastCardObtainEffect`) counts too until its visit removes it, as in the oracle's Q, which
/// reads the class and not `isDone`.
pub fn immediate_or_process_pending(g: &Game) -> bool {
    let grid_up = g.ui.screen == crate::generated::enums::CurrentScreen::Grid;
    [
        &g.fx.top_level,
        &g.fx.top_level_queue,
        &g.fx.list,
        &g.fx.queue,
    ]
    .iter()
    .any(|l| {
        l.iter().any(|e| {
            matches!(e.timing(), Timing::Immediate | Timing::Process)
                && !(grid_up && e.waits_on_grid())
        })
    })
}

/// Whether a DEFERRED effect waits for R-FX's release: one that is not done (O12 holds, and so
/// releases, only effects with `!isDone`; a done one waits for its list's next visit).
pub fn deferred_pending(g: &Game) -> bool {
    [
        &g.fx.top_level,
        &g.fx.top_level_queue,
        &g.fx.list,
        &g.fx.queue,
    ]
    .iter()
    .any(|l| l.iter().any(|e| releases(*e)))
}

/// Whether R-FX releases this effect: DEFERRED and not done.
fn releases(e: Effect) -> bool {
    e.timing() == Timing::Deferred && !e.is_done()
}

/// Whether an effect with logic still to run is in any list: a room transition clears the four
/// lists (J:dungeons/AbstractDungeon.java:1838-1851), which the decision boundary guarantees
/// loses nothing (asserted there). Done effects have none left.
pub fn live_logic_pending(g: &Game) -> bool {
    [
        &g.fx.top_level,
        &g.fx.top_level_queue,
        &g.fx.list,
        &g.fx.queue,
    ]
    .iter()
    .any(|l| l.iter().any(|e| !e.is_done()))
}

/// R-FX: every pending DEFERRED effect completes, in the order Java's next frame would first
/// update them: `topLevelEffects`, `topLevelEffectsQueue`, `effectList`, `effectsQueue`,
/// insertion order within each (DESIGN §4.7). A done one stays in its list (O12 skips effects
/// created done). Called at the decision boundary
/// (`settle::run_until_decision`), before the action-manager call that enters the
/// start-of-turn block, so before the turn-start draw (`game_action_manager::get_next_action`;
/// an action a completion queues is dequeued before the block runs), and at the head of a
/// `DrawCardAction`'s update once the player's turn is over (`DrawCardAction::update`,
/// `game_action_manager::player_turn_over`: the end-of-turn draws of Dark Embrace and Evolve).
/// Completions may create effects; the normal pass loop handles them (a DEFERRED one waits for
/// the next release).
pub fn complete_deferred(g: &mut Game) {
    // The effects pending at the release, taken out of their lists first: an effect a
    // completion creates waits for the next release. The list is the reusable scratch buffer.
    let mut pending = std::mem::take(&mut g.scratch.effects);
    pending.clear();
    for l in [
        &mut g.fx.top_level,
        &mut g.fx.top_level_queue,
        &mut g.fx.list,
        &mut g.fx.queue,
    ] {
        l.retain(|e| {
            if releases(*e) {
                pending.push(*e);
                false
            } else {
                true
            }
        });
    }
    for &e in &pending {
        complete(g, e);
    }
    pending.clear();
    g.scratch.effects = pending;
}

/// The completion logic of one DEFERRED effect.
fn complete(g: &mut Game, e: Effect) {
    match e {
        Effect::BattleStart => battle_start_effect::complete(g),
        Effect::ExhaustCard { c } => {
            cov!(g, Cov::ExhaustCardEffectReleased);
            card_manip::exhaust_card_effect::complete(g, c)
        }
        Effect::ShowCardAndAddToDiscard { card } => {
            cov!(g, Cov::ShowCardReleased);
            card_manip::show_card_and_add_to_discard_effect::complete(g, card)
        }
        Effect::ShowCardAndAddToDrawPile {
            card, random_spot, ..
        } => card_manip::show_card_and_add_to_draw_pile_effect::complete(g, card, random_spot),
        Effect::ShowCardAndObtain { card, .. } => {
            card_manip::show_card_and_obtain_effect::complete(g, card)
        }
        Effect::FastCardObtain { .. } | Effect::ObtainPotion { .. } => {
            unreachable!("{e:?} is IMMEDIATE, not DEFERRED")
        }
        Effect::CampfireSleep { .. }
        | Effect::CampfireSmith { .. }
        | Effect::CampfireToke { .. }
        | Effect::CampfireLift { .. }
        | Effect::CampfireDig { .. }
        | Effect::CampfireRecall { .. }
        | Effect::ObtainKey { .. } => unreachable!("a PROCESS effect is never released"),
    }
}
