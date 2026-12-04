//! The fixed flat action layout (DESIGN §7.2): `A = 256` indices, each with static pointer
//! metadata (`verb`, `src_table`, `src_row`, `tgt_row`) that is sent to Python once.
//!
//! | Index      | Verb           | src (table, row)                       | tgt_row          |
//! |------------|----------------|----------------------------------------|------------------|
//! | 0          | END_TURN       | –                                      | –                |
//! | 1..=70     | PLAY           | cards, hand row h ∈ 0..10: `1 + 7h + (t+1)` | none or 0..6 |
//! | 71..=105   | USE_POTION     | potions, slot s ∈ 0..5: `71 + 7s + (t+1)` | none or 0..6  |
//! | 106..=110  | DISCARD_POTION | potions, slot 0..5                     | –                |
//! | 111..=206  | SELECT_CARD    | cards, row 0..96                       | –                |
//! | 207..=238  | CHOOSE_OPTION  | options, row 0..32                     | –                |
//! | 239        | CONFIRM        | –                                      | –                |
//! | 240        | SKIP           | –                                      | –                |
//! | 241..=255  | reserved       |                                        |                  |
//!
//! "–" is `-1` in `src_row`/`tgt_row` and [`SrcTable::None`] in `src_table`. The layout is
//! versioned by [`LAYOUT_VERSION`]; pytest pins it against a golden file.

/// Number of flat actions.
pub const ACTION_COUNT: usize = 256;
/// Bumped whenever an index changes meaning (never, after the M1 freeze).
pub const LAYOUT_VERSION: u32 = 1;

/// Hand rows 0..10 of the card table are always hand positions.
pub const MAX_HAND: usize = 10;
/// Monster target rows: the non-gone monsters in Java list order.
pub const MAX_MONSTERS: usize = 6;
/// Potion slots addressable by the layout.
pub const MAX_POTIONS: usize = 5;
/// Rows of the `cards` table.
pub const CARD_ROWS: usize = 96;
/// Rows of the `options` table.
pub const OPTION_ROWS: usize = 32;
/// Per source: "no target" plus one index per monster row.
pub const TARGETS_PER_SOURCE: usize = 1 + MAX_MONSTERS;

pub const END_TURN: u16 = 0;
pub const PLAY_BASE: u16 = 1;
pub const USE_POTION_BASE: u16 = PLAY_BASE + (MAX_HAND * TARGETS_PER_SOURCE) as u16; // 71
pub const DISCARD_POTION_BASE: u16 = USE_POTION_BASE + (MAX_POTIONS * TARGETS_PER_SOURCE) as u16; // 106
pub const SELECT_CARD_BASE: u16 = DISCARD_POTION_BASE + MAX_POTIONS as u16; // 111
pub const CHOOSE_OPTION_BASE: u16 = SELECT_CARD_BASE + CARD_ROWS as u16; // 207
pub const CONFIRM: u16 = CHOOSE_OPTION_BASE + OPTION_ROWS as u16; // 239
pub const SKIP: u16 = CONFIRM + 1; // 240
pub const RESERVED_BASE: u16 = SKIP + 1; // 241

const _: () = {
    assert!(USE_POTION_BASE == 71);
    assert!(DISCARD_POTION_BASE == 106);
    assert!(SELECT_CARD_BASE == 111);
    assert!(CHOOSE_OPTION_BASE == 207);
    assert!(CONFIRM == 239);
    assert!(SKIP == 240);
    assert!((RESERVED_BASE as usize) < ACTION_COUNT);
};

/// Action verbs, as written to the static `verb` array.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Verb {
    EndTurn = 0,
    Play = 1,
    UsePotion = 2,
    DiscardPotion = 3,
    SelectCard = 4,
    ChooseOption = 5,
    Confirm = 6,
    Skip = 7,
    Reserved = 8,
}

impl Verb {
    pub const COUNT: usize = 9;
    pub const NAMES: [&'static str; Self::COUNT] = [
        "END_TURN",
        "PLAY",
        "USE_POTION",
        "DISCARD_POTION",
        "SELECT_CARD",
        "CHOOSE_OPTION",
        "CONFIRM",
        "SKIP",
        "RESERVED",
    ];
}

/// Which observation table `src_row` indexes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SrcTable {
    None = 0,
    Cards = 1,
    Potions = 2,
    Options = 3,
}

impl SrcTable {
    pub const COUNT: usize = 4;
    /// Names match the observation table names in the schema (`""` for none).
    pub const NAMES: [&'static str; Self::COUNT] = ["", "cards", "potions", "options"];
}

/// A decoded flat action. Rows and targets are table rows, not game-object identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    EndTurn,
    /// Hand row `hand` (0..10), target monster row (0..6) or none.
    Play {
        hand: u8,
        target: Option<u8>,
    },
    /// Potion slot (0..5), target monster row (0..6) or none.
    UsePotion {
        slot: u8,
        target: Option<u8>,
    },
    DiscardPotion {
        slot: u8,
    },
    /// Card-table row (0..96).
    SelectCard {
        row: u8,
    },
    /// Option-table row (0..32).
    ChooseOption {
        row: u8,
    },
    Confirm,
    Skip,
    Reserved,
}

const fn target_offset(target: Option<u8>) -> u16 {
    match target {
        None => 0,
        Some(t) => t as u16 + 1,
    }
}

impl Action {
    /// The flat index of this action. Panics (at compile time in const contexts) on
    /// out-of-range rows.
    pub const fn index(self) -> u16 {
        match self {
            Action::EndTurn => END_TURN,
            Action::Play { hand, target } => {
                assert!((hand as usize) < MAX_HAND);
                assert!(target_offset(target) as usize <= MAX_MONSTERS);
                PLAY_BASE + hand as u16 * TARGETS_PER_SOURCE as u16 + target_offset(target)
            }
            Action::UsePotion { slot, target } => {
                assert!((slot as usize) < MAX_POTIONS);
                assert!(target_offset(target) as usize <= MAX_MONSTERS);
                USE_POTION_BASE + slot as u16 * TARGETS_PER_SOURCE as u16 + target_offset(target)
            }
            Action::DiscardPotion { slot } => {
                assert!((slot as usize) < MAX_POTIONS);
                DISCARD_POTION_BASE + slot as u16
            }
            Action::SelectCard { row } => {
                assert!((row as usize) < CARD_ROWS);
                SELECT_CARD_BASE + row as u16
            }
            Action::ChooseOption { row } => {
                assert!((row as usize) < OPTION_ROWS);
                CHOOSE_OPTION_BASE + row as u16
            }
            Action::Confirm => CONFIRM,
            Action::Skip => SKIP,
            Action::Reserved => RESERVED_BASE,
        }
    }

    /// Decodes a flat index; `None` if it is outside `0..ACTION_COUNT`.
    pub const fn decode(a: u16) -> Option<Action> {
        const fn tgt(k: u16) -> Option<u8> {
            if k == 0 { None } else { Some((k - 1) as u8) }
        }
        let tps = TARGETS_PER_SOURCE as u16;
        Some(if a == END_TURN {
            Action::EndTurn
        } else if a < USE_POTION_BASE {
            let k = a - PLAY_BASE;
            Action::Play {
                hand: (k / tps) as u8,
                target: tgt(k % tps),
            }
        } else if a < DISCARD_POTION_BASE {
            let k = a - USE_POTION_BASE;
            Action::UsePotion {
                slot: (k / tps) as u8,
                target: tgt(k % tps),
            }
        } else if a < SELECT_CARD_BASE {
            Action::DiscardPotion {
                slot: (a - DISCARD_POTION_BASE) as u8,
            }
        } else if a < CHOOSE_OPTION_BASE {
            Action::SelectCard {
                row: (a - SELECT_CARD_BASE) as u8,
            }
        } else if a < CONFIRM {
            Action::ChooseOption {
                row: (a - CHOOSE_OPTION_BASE) as u8,
            }
        } else if a == CONFIRM {
            Action::Confirm
        } else if a == SKIP {
            Action::Skip
        } else if (a as usize) < ACTION_COUNT {
            Action::Reserved
        } else {
            return None;
        })
    }

    /// Static pointer metadata of this action.
    pub const fn meta(self) -> SlotMeta {
        const fn t(target: Option<u8>) -> i16 {
            match target {
                None => -1,
                Some(t) => t as i16,
            }
        }
        match self {
            Action::EndTurn => SlotMeta::bare(Verb::EndTurn),
            Action::Play { hand, target } => SlotMeta {
                verb: Verb::Play,
                src_table: SrcTable::Cards,
                src_row: hand as i16,
                tgt_row: t(target),
            },
            Action::UsePotion { slot, target } => SlotMeta {
                verb: Verb::UsePotion,
                src_table: SrcTable::Potions,
                src_row: slot as i16,
                tgt_row: t(target),
            },
            Action::DiscardPotion { slot } => SlotMeta {
                verb: Verb::DiscardPotion,
                src_table: SrcTable::Potions,
                src_row: slot as i16,
                tgt_row: -1,
            },
            Action::SelectCard { row } => SlotMeta {
                verb: Verb::SelectCard,
                src_table: SrcTable::Cards,
                src_row: row as i16,
                tgt_row: -1,
            },
            Action::ChooseOption { row } => SlotMeta {
                verb: Verb::ChooseOption,
                src_table: SrcTable::Options,
                src_row: row as i16,
                tgt_row: -1,
            },
            Action::Confirm => SlotMeta::bare(Verb::Confirm),
            Action::Skip => SlotMeta::bare(Verb::Skip),
            Action::Reserved => SlotMeta::bare(Verb::Reserved),
        }
    }

    /// True for the two potion verbs, which the single-legal auto-apply test ignores outside
    /// COMBAT_TURN (DESIGN §7.3).
    pub const fn is_potion_verb(self) -> bool {
        matches!(
            self,
            Action::UsePotion { .. } | Action::DiscardPotion { .. }
        )
    }
}

/// Static per-slot metadata (DESIGN §7.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SlotMeta {
    pub verb: Verb,
    pub src_table: SrcTable,
    pub src_row: i16,
    pub tgt_row: i16,
}

impl SlotMeta {
    const fn bare(verb: Verb) -> Self {
        Self {
            verb,
            src_table: SrcTable::None,
            src_row: -1,
            tgt_row: -1,
        }
    }
}

/// Metadata for every flat index.
pub static LAYOUT: [SlotMeta; ACTION_COUNT] = {
    let mut out = [SlotMeta::bare(Verb::Reserved); ACTION_COUNT];
    let mut a = 0;
    while a < ACTION_COUNT {
        out[a] = match Action::decode(a as u16) {
            Some(act) => act.meta(),
            None => panic!("index in range"),
        };
        a += 1;
    }
    out
};

/// Per-index potion-verb flag, for the auto-apply rule.
pub static IS_POTION_VERB: [bool; ACTION_COUNT] = {
    let mut out = [false; ACTION_COUNT];
    let mut a = 0;
    while a < ACTION_COUNT {
        out[a] = matches!(LAYOUT[a].verb, Verb::UsePotion | Verb::DiscardPotion);
        a += 1;
    }
    out
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_index_round_trip() {
        for a in 0..ACTION_COUNT as u16 {
            let act = Action::decode(a).unwrap();
            if act != Action::Reserved {
                assert_eq!(act.index(), a, "{act:?}");
            }
        }
        assert_eq!(Action::decode(256), None);
    }

    #[test]
    fn design_formulas() {
        // PLAY: 1 + 7h + (t+1); USE_POTION: 71 + 7s + (t+1).
        for h in 0..10u8 {
            assert_eq!(
                Action::Play {
                    hand: h,
                    target: None
                }
                .index(),
                1 + 7 * h as u16
            );
            for t in 0..6u8 {
                let a = Action::Play {
                    hand: h,
                    target: Some(t),
                };
                assert_eq!(a.index(), 1 + 7 * h as u16 + t as u16 + 1);
            }
        }
        assert_eq!(
            Action::Play {
                hand: 9,
                target: Some(5)
            }
            .index(),
            70
        );
        assert_eq!(
            Action::UsePotion {
                slot: 4,
                target: Some(5)
            }
            .index(),
            105
        );
        assert_eq!(Action::DiscardPotion { slot: 4 }.index(), 110);
        assert_eq!(Action::SelectCard { row: 95 }.index(), 206);
        assert_eq!(Action::ChooseOption { row: 31 }.index(), 238);
    }

    #[test]
    fn metadata_is_unique_per_non_reserved_slot() {
        let mut seen = std::collections::BTreeSet::new();
        for m in LAYOUT.iter().filter(|m| m.verb != Verb::Reserved) {
            assert!(seen.insert((m.verb as u8, m.src_table as u8, m.src_row, m.tgt_row)));
        }
        assert_eq!(seen.len(), RESERVED_BASE as usize);
        assert!(IS_POTION_VERB[71] && IS_POTION_VERB[110] && !IS_POTION_VERB[70]);
    }
}
