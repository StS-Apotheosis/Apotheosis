//! Java: com/megacrit/cardcrawl/characters/AbstractPlayer.java (`playCard`, :1466-1485, and the
//! targeting rule of `updateInput`, :847/:996), com/megacrit/cardcrawl/ui/buttons/
//! EndTurnButton.java (`disable(true)`), the select and reward screens' clicks
//! (`screens/select/HandCardSelectScreen.java`, `screens/select/GridCardSelectScreen.java`,
//! `screens/CardRewardScreen.java` with `ui/buttons/SkipCardButton.java` and
//! `ui/buttons/SingingBowlButton.java`, `screens/CombatRewardScreen.java` with
//! `ui/buttons/ProceedButton.java` and `ui/buttons/CancelButton.java`, the map, boss relic,
//! campfire, chest, merchant and shop clicks) and com/megacrit/cardcrawl/ui/panels/PotionPopUp.java (the potion
//! verbs and target rule, :201-298) — the inputs, their legality and the ActionDesc language of
//! docs/contracts/protocol.md §7, byte for byte the oracle's (java/oracle/src/sts/oracle/
//! Decisions.java; the out-of-combat grammar of §7.3: `opt i`, `confirm`, `skip`, `pick grid
//! i`, `potion s tn`, `discard_potion s`).

use std::fmt;

use crate::actions::Action;
use crate::actions::common::instant_kill_action::InstantKillAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card;
use crate::cards::card_queue_item::CardQueueItem;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::{CardTarget, CurrentScreen, RoomPhase};
use crate::generated::ids::PowerId;
use crate::potions;
use crate::screens::boss_relic_select_screen::{self, BossRelicClick};
use crate::screens::card_reward_screen::{self, RewardClick};
use crate::screens::combat_reward_screen::{self, RewardScreenClick};
use crate::screens::dungeon_map_screen;
use crate::screens::grid_select_screen::{self, GridClick};
use crate::screens::hand_card_select_screen::{self, HandClick};
use crate::settle::{self, DecisionKind};
use crate::shop::shop_screen;
use crate::ui::end_turn_button;
use crate::ui::potion_pop_up::PotionClick;

/// One agent input. Indices are concrete Java indices: `hand` is the position in `player.hand`,
/// `target` the monster's position in `room.monsters.monsters`, a grid pick the position in
/// `gridSelectScreen.targetGroup.group`, a choice pick the position in
/// `cardRewardScreen.rewardGroup`, `slot` the position in `player.potions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Input {
    /// COMBAT_TURN: play a hand card.
    Play { hand: usize, target: Option<usize> },
    /// COMBAT_TURN: end the turn.
    End,
    /// HAND_SELECT: select hand card `i` (its hotkey).
    PickHand(usize),
    /// GRID_SELECT: select card `i` of the grid.
    PickGrid(usize),
    /// CARD_CHOICE, CARD_REWARD: pick card `i` of the reward group.
    PickChoice(usize),
    /// HAND_SELECT, GRID_SELECT (and the deck grids): the screen's confirm button;
    /// COMBAT_REWARD and MAP (a done room): the Proceed button.
    Confirm,
    /// GRID_SELECT (and the deck grids): the overlay cancel button; CARD_CHOICE, CARD_REWARD:
    /// the skip button; COMBAT_REWARD: the overlay cancel button of a labelled screen;
    /// BOSS_RELIC: the screen's skip.
    Skip,
    /// COMBAT_TURN: use (or throw) the potion in `slot`, at monster `target` when it requires a
    /// target; out of combat: use the untargeted potion in `slot` (`tn`).
    Potion { slot: usize, target: Option<usize> },
    /// Every decision: discard the potion in `slot`.
    DiscardPotion(usize),
    /// Out of combat (protocol.md §7.3): the i-th option of the decision's own list, the
    /// oracle's `opt i` (java/oracle/src/sts/oracle/Decisions.java): NEOW and EVENT the i-th
    /// dialog button (enabled ones only; the Wheel of Change's `opt 0` spins); MATCH_GAME the
    /// i-th face-down card; MAP the i-th selectable node in `AbstractDungeon.map` order (rows
    /// bottom-up, then x; the boss node is `opt 0`); COMBAT_REWARD reward item i; CARD_REWARD
    /// `opt 0` for Singing Bowl; BOSS_RELIC relic i; SHOP `opt 0` opens the merchant, on the
    /// screen item i of colored cards, colorless cards, relics, potions, then the purge (every
    /// slot counts, sold out or not); CAMPFIRE the i-th usable option; CHEST `opt 0` opens it.
    Opt(usize),
    /// COMBAT_TURN of a `survival` episode only (test-only, M5; protocol.md §7.2;
    /// notes/design.md "M5 verification route"): `auto_win` queues `InstantKillAction` at the
    /// bottom for every monster that is not dead, dying, half-dead or escaped, in group order,
    /// then settles like any input. Never in the env's action layout.
    AutoWin,
}

impl fmt::Display for Input {
    /// The protocol's grammar (§7.1): `play <h> t<k>|tn`, `end`, `pick hand <i>`,
    /// `pick grid <i>`, `pick choice <i>`, `confirm`, `skip`, `potion <s> t<k>|tn`,
    /// `discard_potion <s>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Input::Play {
                hand,
                target: Some(k),
            } => write!(f, "play {hand} t{k}"),
            Input::Play { hand, target: None } => write!(f, "play {hand} tn"),
            Input::End => f.write_str("end"),
            Input::PickHand(i) => write!(f, "pick hand {i}"),
            Input::PickGrid(i) => write!(f, "pick grid {i}"),
            Input::PickChoice(i) => write!(f, "pick choice {i}"),
            Input::Confirm => f.write_str("confirm"),
            Input::Skip => f.write_str("skip"),
            Input::Potion {
                slot,
                target: Some(k),
            } => write!(f, "potion {slot} t{k}"),
            Input::Potion { slot, target: None } => write!(f, "potion {slot} tn"),
            Input::DiscardPotion(slot) => write!(f, "discard_potion {slot}"),
            Input::Opt(i) => write!(f, "opt {i}"),
            Input::AutoWin => f.write_str("auto_win"),
        }
    }
}

/// A string that is not an input of the grammar the engine speaks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseInputError(pub String);

impl fmt::Display for ParseInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a combat input: {:?}", self.0)
    }
}

impl std::error::Error for ParseInputError {}

/// `int = "0" / %x31-39 *DIGIT`: decimal, no sign, no leading zeros.
fn parse_index(s: &str) -> Option<usize> {
    if s.is_empty() || (s.len() > 1 && s.starts_with('0')) || !s.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    s.parse().ok()
}

impl std::str::FromStr for Input {
    type Err = ParseInputError;

    fn from_str(s: &str) -> Result<Input, ParseInputError> {
        let err = || ParseInputError(s.to_string());
        match s {
            "end" => return Ok(Input::End),
            "confirm" => return Ok(Input::Confirm),
            "skip" => return Ok(Input::Skip),
            "auto_win" => return Ok(Input::AutoWin),
            _ => {}
        }
        let parts: Vec<&str> = s.split(' ').collect();
        let target = |t: &str| -> Result<Option<usize>, ParseInputError> {
            if t == "tn" {
                return Ok(None);
            }
            let k = t.strip_prefix('t').ok_or_else(err)?;
            Ok(Some(parse_index(k).ok_or_else(err)?))
        };
        match parts.as_slice() {
            ["pick", "hand", i] => Ok(Input::PickHand(parse_index(i).ok_or_else(err)?)),
            ["pick", "grid", i] => Ok(Input::PickGrid(parse_index(i).ok_or_else(err)?)),
            ["pick", "choice", i] => Ok(Input::PickChoice(parse_index(i).ok_or_else(err)?)),
            ["play", h, t] => {
                let hand = parse_index(h).ok_or_else(err)?;
                Ok(Input::Play {
                    hand,
                    target: target(t)?,
                })
            }
            ["potion", sl, t] => {
                let slot = parse_index(sl).ok_or_else(err)?;
                Ok(Input::Potion {
                    slot,
                    target: target(t)?,
                })
            }
            ["discard_potion", sl] => Ok(Input::DiscardPotion(parse_index(sl).ok_or_else(err)?)),
            ["opt", i] => Ok(Input::Opt(parse_index(i).ok_or_else(err)?)),
            _ => Err(err()),
        }
    }
}

/// The protocol string of an input written into a stack buffer: the sort key of the legal list
/// (byte order of the strings, protocol.md §7.2) without allocating.
struct KeyBuf {
    buf: [u8; 48],
    len: usize,
}

impl fmt::Write for KeyBuf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len + s.len();
        if end > self.buf.len() {
            return Err(fmt::Error);
        }
        self.buf[self.len..end].copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

impl Input {
    fn key(&self) -> KeyBuf {
        use fmt::Write as _;
        let mut k = KeyBuf {
            buf: [0; 48],
            len: 0,
        };
        write!(k, "{self}").expect("an input's string fits 48 bytes");
        k
    }
}

/// The kind of the non-terminal decision the game is at (D ∧ Q, not over), if any.
fn at_decision(g: &Game) -> Option<DecisionKind> {
    if g.player.c.is_dead || g.outcome.is_some() {
        return None;
    }
    settle::decision_now(g)
}

/// Whether a hand card may target monster `m` (card-targetable: `!isDying && !isEscaping &&
/// currentHealth > 0`, AbstractPlayer:847, 996) and can be used on it.
fn can_target(g: &Game, c: crate::cards::CardRef, m: &crate::monsters::Monster) -> bool {
    !m.c.is_dying && !m.c.is_escaping && m.c.hp > 0 && abstract_card::can_use(g, c, Some(m.r))
}

/// Whether a card with this target type is played at a monster.
fn targets_enemy(t: CardTarget) -> bool {
    t == CardTarget::Enemy || t == CardTarget::SelfAndEnemy
}

/// Whether a potion may be thrown at monster `m`: target mode takes the first hovered monster
/// that is not dying (J:ui/panels/PotionPopUp.java:212-219), and an escaped monster is gone
/// (protocol.md §7.2). Half-dead monsters are potion-targetable (DESIGN V6).
fn potion_targetable(m: &crate::monsters::Monster) -> bool {
    !m.c.is_dying && !m.escaped
}

/// Which potion verbs a decision offers (the oracle's `combatTurn` and `addPotionVerbs`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum PotionMode {
    /// COMBAT_TURN: use (at each potion-targetable monster when `targetRequired`) and discard.
    CombatTurn,
    /// An in-combat select screen: discard only (DESIGN §7.2's one exclusion).
    InCombatSelect,
    /// Out of combat (`room.phase != COMBAT`): use when `!targetRequired`, and discard
    /// (J:ui/panels/PotionPopUp.java:259-279; `Decisions.addPotionVerbs`).
    OutOfCombat,
}

/// The potion mode of a decision kind at the current room phase.
fn potion_mode(g: &Game, kind: DecisionKind) -> PotionMode {
    if g.room.phase != RoomPhase::Combat {
        PotionMode::OutOfCombat
    } else if kind == DecisionKind::CombatTurn {
        PotionMode::CombatTurn
    } else {
        PotionMode::InCombatSelect
    }
}

/// The potion verbs of slot `s` (protocol.md §7.2) under `mode`: use when `canUse()` (targeted at
/// each potion-targetable monster in combat; untargeted ones only out of combat); discard when
/// `canDiscard()`, at every decision. None for an empty `PotionSlot`.
fn potion_inputs(g: &Game, s: usize, mode: PotionMode, mut push: impl FnMut(Input)) {
    let Some(p) = &g.player.potions[s] else {
        return;
    };
    let targeted = p.id.def().target_required;
    let usable = match mode {
        PotionMode::CombatTurn => true,
        PotionMode::InCombatSelect => false,
        PotionMode::OutOfCombat => !targeted,
    };
    if usable && potions::can_use(g, s) {
        if targeted {
            for (k, m) in g.mons.list.iter().enumerate() {
                if potion_targetable(m) {
                    push(Input::Potion {
                        slot: s,
                        target: Some(k),
                    });
                }
            }
        } else {
            push(Input::Potion {
                slot: s,
                target: None,
            });
        }
    }
    if potions::can_discard(g, s) {
        push(Input::DiscardPotion(s));
    }
}

/// The non-potion inputs of a decision of `kind`, in the screen's own order (unsorted).
fn screen_inputs(g: &Game, kind: DecisionKind, mut push: impl FnMut(Input)) {
    match kind {
        DecisionKind::Terminal => unreachable!("no inputs at TERMINAL"),
        DecisionKind::CombatTurn => {
            push(Input::End);
            if g.cfg.survival {
                push(Input::AutoWin);
            }
            for (h, &c) in g.player.hand.iter().enumerate() {
                if targets_enemy(g.cards[c].target) {
                    for (k, m) in g.mons.list.iter().enumerate() {
                        if can_target(g, c, m) {
                            push(Input::Play {
                                hand: h,
                                target: Some(k),
                            });
                        }
                    }
                } else if abstract_card::can_use(g, c, None) {
                    push(Input::Play {
                        hand: h,
                        target: None,
                    });
                }
            }
        }
        DecisionKind::HandSelect => hand_card_select_screen::legal(g, |c| {
            push(match c {
                HandClick::Pick(i) => Input::PickHand(i),
                HandClick::Confirm => Input::Confirm,
            })
        }),
        DecisionKind::GridSelect | DecisionKind::DeckSelect => grid_select_screen::legal(g, |c| {
            push(match c {
                GridClick::Pick(i) => Input::PickGrid(i),
                GridClick::Confirm => Input::Confirm,
                GridClick::Cancel => Input::Skip,
            })
        }),
        DecisionKind::CardChoice | DecisionKind::CardReward => card_reward_screen::legal(g, |c| {
            push(match c {
                RewardClick::Pick(i) => Input::PickChoice(i),
                RewardClick::Skip => Input::Skip,
                // The Singing Bowl button (hidden in combat): `opt 0`.
                RewardClick::Bowl => Input::Opt(0),
            })
        }),
        DecisionKind::CombatReward => combat_reward_screen::legal(g, |c| {
            push(match c {
                RewardScreenClick::Item(i) => Input::Opt(i),
                RewardScreenClick::Proceed | RewardScreenClick::MapButton => Input::Confirm,
                RewardScreenClick::Cancel | RewardScreenClick::DeckButton => Input::Skip,
            })
        }),
        DecisionKind::Map => {
            if g.ui.screen == CurrentScreen::Map {
                let mut i = 0;
                dungeon_map_screen::legal(g, |_| {
                    push(Input::Opt(i));
                    i += 1;
                });
            } else {
                // A done room: the Proceed button.
                push(Input::Confirm);
            }
        }
        DecisionKind::BossRelic => boss_relic_select_screen::legal(g, |c| {
            push(match c {
                BossRelicClick::Pick(i) => Input::Opt(i),
                BossRelicClick::Skip => Input::Skip,
            })
        }),
        DecisionKind::Campfire => {
            if let Some(c) = &g.room.campfire {
                for (i, _) in c.usable().enumerate() {
                    push(Input::Opt(i));
                }
            }
        }
        DecisionKind::Chest => {
            push(Input::Opt(0));
            // The treasure rooms are COMPLETE and the decision waits for Proceed
            // (`settle::d_screens`): `confirm` leaves without opening the chest (the oracle's
            // `Decisions.chest`; notes/archive/m3.review.md item 15).
            push(Input::Confirm);
        }
        // NEOW, EVENT: `opt i` per enabled dialog button (the Wheel's spin button); MATCH_GAME:
        // `opt i` per face-down card (`crate::events::legal`).
        DecisionKind::Neow | DecisionKind::Event | DecisionKind::MatchGame => {
            crate::events::legal(g, |i| push(Input::Opt(i)))
        }
        DecisionKind::Shop => {
            if g.ui.screen == CurrentScreen::Shop {
                // The shop screen (the oracle's `Decisions.shop`): `opt i` per offered item,
                // `i` counting every listed entry; `skip` (the overlay cancel button) leaves.
                shop_screen::legal(g, |i, _| push(Input::Opt(i)));
                if !g.ui.cancel_button.hidden {
                    push(Input::Skip);
                }
            } else {
                // The shop room (`Decisions.shopRoom`): `opt 0` clicks the merchant, `confirm`
                // is Proceed.
                if g.room.shop.as_ref().is_some_and(|s| s.merchant.is_some()) {
                    push(Input::Opt(0));
                }
                push(Input::Confirm);
            }
        }
    }
}

/// The legal inputs at the current decision (protocol.md §7.2), in the protocol's order (byte
/// order of their strings), written into `out` (cleared first). Empty unless the game is at a
/// non-terminal decision. Allocation-free once `out` has the capacity (the env step path).
pub fn legal_inputs_into(g: &Game, out: &mut Vec<Input>) {
    legal_inputs_unsorted_into(g, out);
    // Every entry is distinct, so an unstable (in-place, allocation-free) sort is exact.
    out.sort_unstable_by(|a, b| {
        let (ka, kb) = (a.key(), b.key());
        ka.buf[..ka.len].cmp(&kb.buf[..kb.len])
    });
}

/// The entries of [`legal_inputs_into`] in the order the rules list them (the screen's inputs,
/// then each potion slot's), not the protocol's: for a caller that reads the list as a set (the
/// env's mask, `sts_env::sts::mask::mask_into`). The protocol's order costs a sort whose every
/// comparison formats two inputs' strings: about a tenth of an env step's instructions (the
/// fastgen profile of 2026-11-10).
pub fn legal_inputs_unsorted_into(g: &Game, out: &mut Vec<Input>) {
    out.clear();
    let kind = match at_decision(g) {
        None | Some(DecisionKind::Terminal) => return,
        Some(k) => k,
    };
    screen_inputs(g, kind, |i| out.push(i));
    let mode = potion_mode(g, kind);
    for s in 0..g.player.potions.len() {
        potion_inputs(g, s, mode, |i| out.push(i));
    }
}

/// The legal inputs at the current decision; see [`legal_inputs_into`].
pub fn legal_inputs(g: &Game) -> Vec<Input> {
    let mut v = Vec::new();
    legal_inputs_into(g, &mut v);
    v
}

/// Whether `input` is in [`legal_inputs`] at the current decision, without building the list.
pub fn is_legal(g: &Game, input: Input) -> bool {
    let Some(kind) = at_decision(g) else {
        return false;
    };
    if kind == DecisionKind::Terminal {
        return false;
    }
    match input {
        Input::Potion { slot, .. } | Input::DiscardPotion(slot) => {
            if slot >= g.player.potions.len() {
                return false;
            }
            let mut found = false;
            potion_inputs(g, slot, potion_mode(g, kind), |i| found |= i == input);
            found
        }
        // The combat turn's plays are checked without enumerating the hand × monsters.
        Input::End => kind == DecisionKind::CombatTurn,
        Input::AutoWin => kind == DecisionKind::CombatTurn && g.cfg.survival,
        Input::Play { hand, target } => {
            if kind != DecisionKind::CombatTurn {
                return false;
            }
            let Some(&c) = g.player.hand.get(hand) else {
                return false;
            };
            match (targets_enemy(g.cards[c].target), target) {
                (true, Some(k)) => g.mons.list.get(k).is_some_and(|m| can_target(g, c, m)),
                (false, None) => abstract_card::can_use(g, c, None),
                _ => false,
            }
        }
        _ => {
            if kind == DecisionKind::CombatTurn {
                return false;
            }
            let mut found = false;
            screen_inputs(g, kind, |i| found |= i == input);
            found
        }
    }
}

/// The legal inputs as protocol strings, sorted by byte order, no duplicates.
pub fn legal_strings(g: &Game) -> Vec<String> {
    let mut v: Vec<String> = legal_inputs(g).iter().map(|i| i.to_string()).collect();
    v.sort();
    v.dedup();
    v
}

/// An input that is not in the current legal list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IllegalInput(pub Input);

impl fmt::Display for IllegalInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is not legal", self.0.to_string())
    }
}

impl std::error::Error for IllegalInput {}

/// Applies a legal input at the decision's pass boundary, the way the oracle injects it
/// (protocol.md §7.2): PLAY adds `new CardQueueItem(c, m)` (energy on use =
/// `EnergyPanel.getCurrentEnergy()`), a Surrounded player facing a targeted card's monster
/// first; END is `endTurnButton.disable(true)`; a screen's pick,
/// confirm, cancel, skip or option is its click, which the screen's `update()` consumes in the
/// next pass's screen stage (the overlay cancel and Proceed buttons in its overlay stage, a
/// chest's or campfire's in its room stage), and a potion input the pop-up's click, which the
/// top panel consumes at the start of the next pass (DESIGN §4.3).
pub fn apply_input(g: &mut Game, input: Input) -> Result<(), IllegalInput> {
    if !is_legal(g, input) {
        return Err(IllegalInput(input));
    }
    let kind = at_decision(g).expect("legal: at a decision");
    match input {
        Input::Play { hand, target } => {
            let c = g.player.hand[hand];
            // `playCard()` (J:characters/AbstractPlayer.java:1466-1486): at a targeted card
            // (ENEMY or SELF_AND_ENEMY: the input names a monster) a Surrounded player turns to
            // face it (:1474-1476; Act 4's Shield and Spear).
            if let Some(k) = target
                && has_power(g, Creature::Player, PowerId::Surrounded)
            {
                g.player.c.flip_horizontal = g.mons.list[k].c.draw_x < g.player.c.draw_x;
            }
            let m = target.map(|k| g.mons.list[k].r);
            let item = CardQueueItem::new(c, m, g.player.energy, false, false);
            g.am.card_queue.push_back(item);
        }
        Input::End => end_turn_button::disable_turn(g, true),
        Input::AutoWin => auto_win(g),
        Input::PickHand(i) => g.ui.hand_select.click = Some(HandClick::Pick(i)),
        Input::PickGrid(i) => g.ui.grid.click = Some(GridClick::Pick(i)),
        Input::PickChoice(i) => g.ui.card_reward.click = Some(RewardClick::Pick(i)),
        Input::Confirm => match kind {
            DecisionKind::HandSelect => g.ui.hand_select.click = Some(HandClick::Confirm),
            DecisionKind::GridSelect | DecisionKind::DeckSelect => {
                g.ui.grid.click = Some(GridClick::Confirm)
            }
            // MAP's `confirm` is the Proceed button of a done room; COMBAT_REWARD's, CHEST's and
            // the shop room's the same button beside the screen, the closed chest or the
            // merchant. A COMBAT_REWARD showing neither Proceed nor the cancel button: the top
            // panel's map button (`combat_reward_screen::legal`), consumed in the top-panel stage.
            DecisionKind::CombatReward if g.ui.proceed.hidden && g.ui.cancel_button.hidden => {
                g.ui.map_button_clicked = true
            }
            DecisionKind::Map
            | DecisionKind::CombatReward
            | DecisionKind::Chest
            | DecisionKind::Shop => g.ui.proceed.clicked = true,
            _ => unreachable!("confirm is legal at {kind:?}"),
        },
        Input::Skip => match kind {
            DecisionKind::CardChoice | DecisionKind::CardReward => {
                g.ui.card_reward.click = Some(RewardClick::Skip)
            }
            // A COMBAT_REWARD showing neither Proceed nor the cancel button: the top panel's deck
            // button, whose deck view's "Return" reopens the labelled screen with its cancel
            // button (`combat_reward_screen::legal`; `top_panel::update`).
            DecisionKind::CombatReward if g.ui.proceed.hidden && g.ui.cancel_button.hidden => {
                g.ui.deck_button_clicked = true
            }
            // The overlay cancel button (J:ui/buttons/CancelButton.java), consumed in the
            // overlay stage: the grids' "Return", a labelled reward screen's exit and the shop
            // screen's "Leave".
            DecisionKind::GridSelect
            | DecisionKind::DeckSelect
            | DecisionKind::CombatReward
            | DecisionKind::Shop => g.ui.cancel_button.clicked = true,
            DecisionKind::BossRelic => g.ui.boss_relic.click = Some(BossRelicClick::Skip),
            _ => unreachable!("skip is legal at {kind:?}"),
        },
        Input::Opt(i) => match kind {
            DecisionKind::CombatReward => g.ui.combat_reward.click = Some(i),
            // CARD_REWARD: `opt 0`, the Singing Bowl button (the only option the screen has).
            DecisionKind::CardReward => g.ui.card_reward.click = Some(RewardClick::Bowl),
            DecisionKind::Map => {
                let mut n = 0;
                let mut picked = None;
                dungeon_map_screen::legal(g, |c| {
                    if n == i {
                        picked = Some(c);
                    }
                    n += 1;
                });
                g.ui.map_screen.click = Some(picked.expect("legal: the i-th node"));
            }
            DecisionKind::BossRelic => g.ui.boss_relic.click = Some(BossRelicClick::Pick(i)),
            DecisionKind::Campfire => {
                let c = g.room.campfire.as_mut().expect("legal: a campfire");
                let button = c.usable().nth(i).expect("legal: the i-th usable option").0;
                c.click = Some(button);
            }
            DecisionKind::Chest => g.room.chest.as_mut().expect("legal: a chest").click = true,
            // The event's dialog button (`pressed`) or its special click (Match and Keep's card,
            // the Wheel's spin), consumed by the event's `update()` in the next pass's room stage.
            DecisionKind::Neow | DecisionKind::Event | DecisionKind::MatchGame => {
                crate::events::apply_opt(g, i)
            }
            DecisionKind::Shop => {
                if g.ui.screen == CurrentScreen::Shop {
                    let mut picked = None;
                    shop_screen::legal(g, |n, c| {
                        if n == i {
                            picked = Some(c);
                        }
                    });
                    g.ui.shop_screen.click = Some(picked.expect("legal: the i-th item"));
                } else {
                    // The merchant's click (`opt 0`), consumed by `Merchant.update` in the room
                    // stage.
                    let s = g.room.shop.as_mut().expect("legal: a shop room");
                    s.merchant.as_mut().expect("legal: the merchant").clicked = true;
                }
            }
            _ => unreachable!("opt is legal at {kind:?}"),
        },
        Input::Potion { slot, target } => {
            g.ui.potion_pop_up.click = Some(PotionClick::Use { slot, target })
        }
        Input::DiscardPotion(slot) => {
            g.ui.potion_pop_up.click = Some(PotionClick::Discard { slot })
        }
    }
    Ok(())
}

/// `auto_win` (a survival episode's COMBAT_TURN; protocol.md §7.2): `InstantKillAction` at the
/// bottom for every monster of `room.monsters.monsters`, in list order, that is not dead
/// (`isDead`), dying (`isDying`), half-dead (`halfDead`) or escaped (`escaped`); the oracle's
/// `Decisions.autoWin` alike. At a COMBAT_TURN decision the action manager is idle, so the next
/// pass's `getNextAction` takes the first, as it takes a played card's queue item. The fight ends
/// through each monster's own `damage` → `die()` (the Darklings die together when the last
/// living one does; Awakened One's first death leaves it half-dead until its rebirth, and the next
/// turn's `auto_win` kills it again).
fn auto_win(g: &mut Game) {
    for i in 0..g.mons.list.len() {
        let m = &g.mons.list[i];
        if m.c.is_dead || m.c.is_dying || m.c.half_dead || m.escaped {
            continue;
        }
        let a = InstantKillAction::new(crate::creature::Creature::Monster(m.r));
        add_to_bottom(g, Action::InstantKill(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The grammar's round trip for every input form, the out-of-combat ones included
    /// (protocol.md §7.1, §7.3).
    #[test]
    fn inputs_round_trip_through_the_grammar() {
        let all = [
            Input::Play {
                hand: 3,
                target: Some(1),
            },
            Input::Play {
                hand: 0,
                target: None,
            },
            Input::End,
            Input::PickHand(2),
            Input::PickGrid(17),
            Input::PickChoice(0),
            Input::Confirm,
            Input::Skip,
            Input::Potion {
                slot: 1,
                target: Some(0),
            },
            Input::Potion {
                slot: 4,
                target: None,
            },
            Input::DiscardPotion(2),
            Input::Opt(0),
            Input::Opt(12),
        ];
        for i in all {
            let s = i.to_string();
            assert_eq!(s.parse::<Input>(), Ok(i), "{s}");
        }
        assert_eq!("opt 0".parse::<Input>(), Ok(Input::Opt(0)));
        for bad in [
            "opt", "opt 01", "opt -1", "opt x", "opt 1 2", "option 1", " opt 1",
        ] {
            assert!(bad.parse::<Input>().is_err(), "{bad}");
        }
        assert_eq!("auto_win".parse::<Input>(), Ok(Input::AutoWin));
        assert_eq!(Input::AutoWin.to_string(), "auto_win");
    }

    fn survival_fight(encounter: crate::generated::ids::EncounterId, survival: bool) -> Game {
        let mut spec = crate::spec::CombatSpec::ironclad_starter(5, encounter);
        spec.survival = survival;
        let mut g = crate::spec::start_combat(&spec, crate::trace::TraceOpts::NONE).unwrap();
        settle::run_until_decision(&mut g);
        assert_eq!(settle::decision_now(&g), Some(DecisionKind::CombatTurn));
        g
    }

    /// `auto_win` (protocol.md §7.2): legal at a COMBAT_TURN of a survival episode only, first
    /// in the byte order of the legal list; a survival spec's player has SURVIVAL_HP of both.
    #[test]
    fn auto_win_is_legal_only_in_a_survival_episodes_combat_turn() {
        use crate::generated::ids::EncounterId;
        let g = survival_fight(EncounterId::Cultist, false);
        assert!(!legal_inputs(&g).contains(&Input::AutoWin));
        assert!(!is_legal(&g, Input::AutoWin));
        assert_eq!(
            apply_input(&mut g.clone(), Input::AutoWin),
            Err(IllegalInput(Input::AutoWin))
        );
        let g = survival_fight(EncounterId::Cultist, true);
        assert_eq!(legal_inputs(&g)[0], Input::AutoWin);
        assert!(is_legal(&g, Input::AutoWin));
        let c = &g.player.c;
        assert_eq!(
            (c.max_hp, c.hp),
            (crate::game::SURVIVAL_HP, crate::game::SURVIVAL_HP)
        );
    }

    /// `auto_win` queues one `InstantKillAction` at the bottom per monster in group order,
    /// skipping the dead, dying, half-dead and escaped ones (notes/design.md "M5 verification
    /// route"), and nothing else; settled, a fight of living monsters ends COMBAT_WON.
    #[test]
    fn auto_win_kills_every_living_monster_in_group_order() {
        use crate::actions::Action;
        use crate::creature::Creature;
        use crate::generated::ids::EncounterId;
        let mut g = survival_fight(EncounterId::GremlinGang, true);
        assert_eq!(g.mons.list.len(), 4);
        g.mons.list[0].c.is_dying = true;
        g.mons.list[1].c.half_dead = true;
        g.mons.list[2].escaped = true;
        // The flags set by hand are no reachable decision, so the queueing is called directly.
        auto_win(&mut g);
        let queued: Vec<Option<Creature>> =
            g.am.actions
                .iter()
                .map(|a| match a {
                    Action::InstantKill(k) => k.base.target,
                    other => panic!("{}", other.class()),
                })
                .collect();
        assert_eq!(queued, [Some(Creature::Monster(g.mons.list[3].r))]);
        // Every living monster, in group order; then the fight ends.
        let mut h = survival_fight(EncounterId::GremlinGang, true);
        apply_input(&mut h, Input::AutoWin).unwrap();
        let order: Vec<Option<Creature>> =
            h.am.actions
                .iter()
                .map(|a| a.base().unwrap().target)
                .collect();
        let want: Vec<Option<Creature>> = h
            .mons
            .list
            .iter()
            .map(|m| Some(Creature::Monster(m.r)))
            .collect();
        assert_eq!(order, want);
        settle::run_until_decision(&mut h);
        assert_eq!(h.outcome, Some(crate::game::Outcome::CombatWon));
        assert!(h.mons.list.iter().all(|m| m.c.hp == 0 && m.c.is_dying));
    }
}
