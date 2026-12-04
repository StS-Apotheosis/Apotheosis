//! The real game's legality in the flat layout, as free functions over `&Game` (DESIGN §7.2,
//! §7.3, §9.4 item 2; M1 plan TE-6, Decision 9). [`super::StsGame`] builds its mask with them, and
//! the lockstep adapter (`sts-oracle`'s `sts_adapter`) renders the legal list it compares with the
//! jar's from the same mask through [`mask_inputs`], so every lockstep decision also checks the
//! round trip engine input → flat action → engine input.
//!
//! - **Legality** is the engine's UI rule set (`sts_engine::input::legal_inputs_into`: END and
//!   PLAY of a card that passes `canUse` at a card-targetable monster at COMBAT_TURN; the select
//!   screens' picks, confirm and cancel at HAND_SELECT and GRID_SELECT, the card choice's picks
//!   and skip at CARD_CHOICE; at each of those decisions DISCARD_POTION of every potion that
//!   `canDiscard()`, and at COMBAT_TURN only USE_POTION of every potion that `canUse()`, at each
//!   potion-targetable monster (`!isDying`, not escaped) when it requires a target: DESIGN
//!   §7.2's one exclusion keeps potion use out of the selects).
//! - **Mapping** ([`Rows`]): a hand position is a hand row (0..10), for PLAY and for a hand
//!   select's pick (SELECT_CARD); a potion slot is a potion row (0..5, USE_POTION and
//!   DISCARD_POTION); a Java monster index is a monster target row, the non-gone monsters (not
//!   dead, not escaped) in list order ([`MonsterRows`]), for PLAY and USE_POTION alike (a
//!   potion-targetable monster is never gone: `isDead` follows `isDying`); a grid pick is the
//!   GRID row of its card's group ([`super::encode::grid_keys`]), and a GRID row's SELECT_CARD
//!   resolves to the group's first unpicked copy in the screen's group order (DESIGN §7.3); a
//!   card choice's pick `i` is the OFFER_CHOICE row `10 + i` (one row per reward card, in screen
//!   order). CONFIRM and SKIP are the screen's confirm and cancel (or skip) buttons. An input
//!   the layout cannot address (hand position ≥ 10, potion slot ≥ 5, a monster past the sixth
//!   row, a grid group past the card table) has no action; the lockstep round trip then fails
//!   loudly instead of the env silently dropping it.
//! - **The lockstep check expands grouped rows** ([`mask_inputs`]): a GRID row's bit stands for
//!   every unpicked copy in its group, so the rendered list equals the engine's (§9.4 item 2).
//! - **Out of combat** (the act episodes, schema 1.8; DESIGN §7.2, protocol.md §7.3): the
//!   oracle's `opt i` is CHOOSE_OPTION row `i` (the i-th row of the `options` table, which
//!   [`super::view::PublicView::for_each_option`] writes in the same order: the decision's own
//!   list), `confirm` is CONFIRM (Proceed, or a deck grid's confirm) and `skip` is SKIP (a card
//!   reward's or the boss relic screen's skip, the overlay cancel, the shop's leave) at every
//!   out-of-combat kind; a deck grid's `pick grid i` is the GRID row of the deck card's group
//!   (DECK_SELECT, like a combat grid) and a card reward's `pick choice i` the OFFER_REWARD row
//!   `10 + i` (CARD_REWARD, like a card choice). The arms are generic over the kind (NEOW, EVENT
//!   and MATCH_GAME map by them), with one exception: on the **shop screen** the oracle's `opt i`
//!   counts the card slots first, and a card is bought by the SELECT_CARD of its OFFER_SHOP row
//!   (`10 + slot`; the trainer's SELECT_CARD on OFFER_SHOP rows), so `opt i` of a card slot is
//!   that SELECT_CARD and `opt i` of the relic, potion and purge slots is CHOOSE_OPTION row
//!   `i − cards` ([`Rows::shop_cards`]); the shop room's merchant `opt 0` is CHOOSE_OPTION row 0.
//!   An option past the 32 option rows has no action (the round trip fails loudly).
//!
//! Allocation-free given buffers with capacity (the env step path).

use super::encode::{CardRow, grid_keys};
use super::view::{MonsterRows, PublicView, SelectScreen};
use crate::layout::{Action, CARD_ROWS, MAX_HAND, MAX_POTIONS, OPTION_ROWS};
use crate::schema::cb;
use sts_engine::Game;
use sts_engine::input::{self, Input};
use sts_engine::settle::{self, DecisionKind as EngineKind};

/// No pick: a card row that is not a pickable GRID row.
const NO_PICK: u32 = u32::MAX;

/// What the layout's rows mean at the current decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rows {
    /// The monster target rows (PLAY, USE_POTION).
    pub monsters: MonsterRows,
    /// The select screen that is up, if any (SELECT_CARD, CONFIRM and SKIP address it).
    pub select: Option<SelectScreen>,
    /// The engine's decision kind (`None` when the game is not at a decision): the out-of-combat
    /// kinds take CHOOSE_OPTION, CONFIRM and SKIP without a select screen (module docs).
    pub kind: Option<EngineKind>,
    /// At a GRID_SELECT or DECK_SELECT: the grid index card row `r`'s pick resolves to (its
    /// group's first unpicked copy), or [`NO_PICK`].
    grid_pick: [u32; CARD_ROWS],
    /// At a CARD_CHOICE or CARD_REWARD: the reward cards, one OFFER_CHOICE (OFFER_REWARD) row
    /// each from card row [`MAX_HAND`] on (at most the card table's rows past the hand).
    choices: usize,
    /// On the shop screen: its card slots, one OFFER_SHOP row each from card row [`MAX_HAND`]
    /// on, which the oracle's `opt i` counts first (module docs); 0 elsewhere.
    pub shop_cards: usize,
    /// Whether the shop screen is up (the card-slot mapping applies).
    shop_screen: bool,
}

impl Rows {
    /// Whether the decision is one of the out-of-combat kinds (5-15), whose own buttons are
    /// CHOOSE_OPTION, CONFIRM and SKIP (module docs).
    fn out_of_combat(&self) -> bool {
        self.kind
            .is_some_and(|k| k != EngineKind::Terminal && !k.in_combat())
    }

    /// Whether CONFIRM and SKIP address something: a select screen's buttons, or an
    /// out-of-combat decision's.
    fn has_buttons(&self) -> bool {
        self.select.is_some() || self.out_of_combat()
    }

    /// The grid index card row `row`'s SELECT_CARD resolves to at a GRID_SELECT, if any.
    pub fn grid_pick(&self, row: usize) -> Option<usize> {
        match self.grid_pick.get(row) {
            Some(&i) if i != NO_PICK => Some(i as usize),
            _ => None,
        }
    }
}

/// The monster target rows of `g` (DESIGN §7.2).
pub fn monster_rows(g: &Game) -> MonsterRows {
    PublicView::new(g).monster_rows()
}

/// The rows of `g`'s current decision; `scratch` holds the grid's sorted keys (cleared first).
pub fn rows_into(g: &Game, scratch: &mut Vec<(CardRow, u32)>) -> Rows {
    let v = PublicView::new(g);
    // The decision the game is at (`input::legal_inputs_into`'s test): none once it is over.
    let kind = if g.player.c.is_dead || g.outcome.is_some() {
        None
    } else {
        settle::decision_now(g)
    };
    let mut grid_pick = [NO_PICK; CARD_ROWS];
    scratch.clear();
    if let Some(grid) = v.grid() {
        grid_keys(&grid, scratch);
        let mut row = MAX_HAND;
        let mut i = 0;
        while i < scratch.len() && row < CARD_ROWS {
            let mut j = i + 1;
            while j < scratch.len() && scratch[j].0 == scratch[i].0 {
                j += 1;
            }
            if scratch[i].0.b[cb::SELECTED] == 0 {
                grid_pick[row] = scratch[i].1;
            }
            row += 1;
            i = j;
        }
    }
    Rows {
        monsters: v.monster_rows(),
        select: v.select().map(|s| s.screen),
        kind,
        grid_pick,
        choices: v.choices().len().min(CARD_ROWS - MAX_HAND),
        shop_cards: v.shop_card_count().min(CARD_ROWS - MAX_HAND),
        shop_screen: v.shop_screen_up(),
    }
}

/// The rows of `g`'s current decision.
pub fn rows(g: &Game) -> Rows {
    rows_into(g, &mut Vec::new())
}

/// The flat action of an engine input, given the rows (`None` if the layout cannot address it,
/// or for a grid pick of a copy that is not its group's first unpicked one: the group's row
/// resolves to that first copy).
pub fn action_of_rows(rows: &Rows, i: Input) -> Option<Action> {
    match i {
        Input::End => Some(Action::EndTurn),
        Input::Play { hand, target } => {
            if hand >= MAX_HAND {
                return None;
            }
            let target = match target {
                None => None,
                Some(k) => Some(rows.monsters.row_of(k)? as u8),
            };
            Some(Action::Play {
                hand: hand as u8,
                target,
            })
        }
        Input::PickHand(h) if rows.select == Some(SelectScreen::Hand) && h < MAX_HAND => {
            Some(Action::SelectCard { row: h as u8 })
        }
        Input::PickGrid(k)
            if matches!(rows.select, Some(SelectScreen::Grid | SelectScreen::Deck)) =>
        {
            (MAX_HAND..CARD_ROWS)
                .find(|&r| rows.grid_pick(r) == Some(k))
                .map(|r| Action::SelectCard { row: r as u8 })
        }
        Input::PickChoice(i)
            if matches!(
                rows.select,
                Some(SelectScreen::Choice | SelectScreen::Reward)
            ) && i < rows.choices =>
        {
            Some(Action::SelectCard {
                row: (MAX_HAND + i) as u8,
            })
        }
        Input::Confirm if rows.has_buttons() => Some(Action::Confirm),
        Input::Skip if rows.has_buttons() => Some(Action::Skip),
        // The shop screen: a card slot is its OFFER_SHOP row's SELECT_CARD, the other slots
        // the option rows after the cards (module docs).
        Input::Opt(i) if rows.out_of_combat() && rows.shop_screen => {
            if i < rows.shop_cards {
                Some(Action::SelectCard {
                    row: (MAX_HAND + i) as u8,
                })
            } else {
                let k = i - rows.shop_cards;
                (k < OPTION_ROWS).then_some(Action::ChooseOption { row: k as u8 })
            }
        }
        // The decision's i-th option is option row i (module docs).
        Input::Opt(i) if rows.out_of_combat() && i < OPTION_ROWS => {
            Some(Action::ChooseOption { row: i as u8 })
        }
        Input::Potion { slot, target } => {
            if slot >= MAX_POTIONS {
                return None;
            }
            let target = match target {
                None => None,
                Some(k) => Some(rows.monsters.row_of(k)? as u8),
            };
            Some(Action::UsePotion {
                slot: slot as u8,
                target,
            })
        }
        Input::DiscardPotion(slot) if slot < MAX_POTIONS => {
            Some(Action::DiscardPotion { slot: slot as u8 })
        }
        _ => None,
    }
}

/// The Java monster index of an optional target row (`Err` for a row with no monster).
fn target_of_row(rows: &Rows, target: Option<u8>) -> Result<Option<usize>, ()> {
    let m = &rows.monsters;
    match target {
        None => Ok(None),
        Some(r) if (r as usize) < m.n => Ok(Some(m.idx[r as usize])),
        Some(_) => Err(()),
    }
}

/// The engine input of a flat action, given the rows (`None` for a verb the real game has no
/// input for yet, a target row with no monster, or a card row the current select does not
/// address).
pub fn input_of_rows(rows: &Rows, a: Action) -> Option<Input> {
    match a {
        Action::EndTurn => Some(Input::End),
        Action::Play { hand, target } => Some(Input::Play {
            hand: hand as usize,
            target: target_of_row(rows, target).ok()?,
        }),
        Action::UsePotion { slot, target } => Some(Input::Potion {
            slot: slot as usize,
            target: target_of_row(rows, target).ok()?,
        }),
        Action::DiscardPotion { slot } => Some(Input::DiscardPotion(slot as usize)),
        // The shop screen's card slots (module docs).
        Action::SelectCard { row } if rows.shop_screen => (row as usize)
            .checked_sub(MAX_HAND)
            .filter(|&i| i < rows.shop_cards)
            .map(Input::Opt),
        Action::ChooseOption { row } if rows.shop_screen => rows
            .out_of_combat()
            .then_some(Input::Opt(rows.shop_cards + row as usize)),
        Action::SelectCard { row } => match rows.select? {
            SelectScreen::Hand => {
                ((row as usize) < MAX_HAND).then_some(Input::PickHand(row as usize))
            }
            SelectScreen::Grid | SelectScreen::Deck => {
                rows.grid_pick(row as usize).map(Input::PickGrid)
            }
            SelectScreen::Choice | SelectScreen::Reward => (row as usize)
                .checked_sub(MAX_HAND)
                .filter(|&i| i < rows.choices)
                .map(Input::PickChoice),
        },
        Action::ChooseOption { row } => rows.out_of_combat().then_some(Input::Opt(row as usize)),
        Action::Confirm => rows.has_buttons().then_some(Input::Confirm),
        Action::Skip => rows.has_buttons().then_some(Input::Skip),
        _ => None,
    }
}

/// The flat action of an engine input at `g`'s current decision.
pub fn action_of(g: &Game, i: Input) -> Option<Action> {
    action_of_rows(&rows(g), i)
}

/// The engine input of a flat action at `g`'s current decision.
pub fn input_of(g: &Game, a: Action) -> Option<Input> {
    input_of_rows(&rows(g), a)
}

/// Writes the legality mask of `g`'s current decision into `mask` (`ACTION_COUNT` bytes, cleared
/// first; all zero unless the game is at a decision). `legal`
/// receives the engine's legal inputs (cleared first; as a set: in the rules' order, not the
/// protocol's, `input::legal_inputs_unsorted_into`), `scratch` the grid's sorted keys. Returns
/// the rows the mapping used.
pub fn mask_into(
    g: &Game,
    legal: &mut Vec<Input>,
    mask: &mut [u8],
    scratch: &mut Vec<(CardRow, u32)>,
) -> Rows {
    mask.fill(0);
    input::legal_inputs_unsorted_into(g, legal);
    let rows = rows_into(g, scratch);
    for i in legal.iter() {
        if let Some(a) = action_of_rows(&rows, *i) {
            mask[a.index() as usize] = 1;
        }
    }
    rows
}

/// The engine inputs the mask of `g`'s current decision stands for, in flat-index order: every
/// set bit decoded back through [`input_of_rows`], a GRID row's bit expanded to every unpicked
/// copy of its group (DESIGN §9.4 item 2), into `out` (cleared first). Equal, as a set, to
/// `input::legal_inputs` exactly when every legal input has an action and the mapping is a
/// bijection up to that grouping; the lockstep adapter checks that (Decision 9).
pub fn mask_inputs(g: &Game, out: &mut Vec<Input>) {
    let mut legal = Vec::new();
    let mut mask = [0u8; crate::layout::ACTION_COUNT];
    let mut keys = Vec::new();
    let rows = mask_into(g, &mut legal, &mut mask, &mut keys);
    out.clear();
    for (idx, &bit) in mask.iter().enumerate() {
        if bit == 0 {
            continue;
        }
        let a = Action::decode(idx as u16).expect("a set mask bit is a layout action");
        let Some(i) = input_of_rows(&rows, a) else {
            panic!("mask bit {idx} ({a:?}) decodes to no engine input");
        };
        match (a, i) {
            (Action::SelectCard { .. }, Input::PickGrid(first)) => {
                // Every unpicked copy of the row's group: the keys' run that starts at `first`.
                let at = keys
                    .iter()
                    .position(|&(_, k)| k as usize == first)
                    .expect("a grid row's pick is in the grid");
                let key = keys[at].0;
                for &(k, j) in &keys[at..] {
                    if k != key {
                        break;
                    }
                    out.push(Input::PickGrid(j as usize));
                }
            }
            _ => out.push(i),
        }
    }
}

/// The protocol strings of [`mask_inputs`], sorted by byte order (protocol.md §7.2): the legal
/// list as the env's mask renders it.
pub fn mask_legal_strings(g: &Game) -> Vec<String> {
    let mut inputs = Vec::new();
    mask_inputs(g, &mut inputs);
    let mut v: Vec<String> = inputs.iter().map(|i| i.to_string()).collect();
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use sts_engine::generated::ids::EncounterId;
    use sts_engine::settle::run_until_decision;
    use sts_engine::spec::{CombatSpec, start_combat};
    use sts_engine::trace::TraceOpts;

    fn game(seed: i64, e: EncounterId) -> Game {
        let spec = CombatSpec::ironclad_starter(seed, e);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        run_until_decision(&mut g);
        g
    }

    #[test]
    fn round_trip_is_the_legal_list() {
        let mut g = game(11, EncounterId::Cultists3);
        assert_eq!(mask_legal_strings(&g), input::legal_strings(&g));
        // Dead monster 0 (HP 0): its row goes, the others move up, the strings keep Java indices.
        g.mons.list[0].c.is_dead = true;
        g.mons.list[0].c.hp = 0;
        let s = mask_legal_strings(&g);
        assert_eq!(s, input::legal_strings(&g));
        assert!(s.iter().any(|x| x.ends_with(" t2")) && !s.iter().any(|x| x.ends_with(" t0")));
        assert_eq!(
            action_of(
                &g,
                Input::Play {
                    hand: 0,
                    target: Some(2)
                }
            ),
            Some(Action::Play {
                hand: 0,
                target: Some(1)
            })
        );
        assert_eq!(
            input_of(
                &g,
                Action::Play {
                    hand: 3,
                    target: Some(0)
                }
            ),
            Some(Input::Play {
                hand: 3,
                target: Some(1)
            })
        );
        assert_eq!(
            input_of(
                &g,
                Action::Play {
                    hand: 3,
                    target: Some(2)
                }
            ),
            None,
            "row 2 is empty with two monsters left"
        );
        assert_eq!(
            action_of(
                &g,
                Input::Play {
                    hand: 10,
                    target: None
                }
            ),
            None
        );
        // No select screen is up: the select verbs address nothing.
        assert_eq!(input_of(&g, Action::Confirm), None);
        assert_eq!(input_of(&g, Action::Skip), None);
        assert_eq!(input_of(&g, Action::SelectCard { row: 0 }), None);
        assert_eq!(action_of(&g, Input::PickHand(0)), None);
        assert_eq!(action_of(&g, Input::Confirm), None);
    }
}
