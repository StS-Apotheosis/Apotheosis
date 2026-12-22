//! Java: com/megacrit/cardcrawl/events/city/TheJoust.java — bet 50 gold on the murderer (100
//! back on a win) or on the owner (250 back), then watch: the owner wins with 30% on `miscRng`,
//! rolled when the watch button is pressed and shown at the next one.

use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::{rng, site};

/// `TheJoust` (`The Joust`).
pub struct TheJoust;

/// The generated id the class registers under (`EventId::TheJoust`).
pub const ID: EventId = EventId::TheJoust;

/// `WIN_OWNER`, `WIN_MURDERER`, `BET_AMT` (:27-29).
pub const WIN_OWNER: i32 = 250;
pub const WIN_MURDERER: i32 = 100;
pub const BET_AMT: i32 = 50;

crate::java_enum! {
    /// `TheJoust.CUR_SCREEN` (:143-149).
    pub enum CurScreen { Halt = "HALT", Explanation = "EXPLANATION", PreJoust = "PRE_JOUST", Joust = "JOUST", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// J:events/city/TheJoust.java:25-30. `joustTimer` and `clangCount` (:31-32) pace the clangs'
    /// screen shakes and sounds: display (the oracle gate's `UNDECLARED_ALLOWED`; no oracle
    /// readiness reads them: `Decisions.event` waits on the event's `waitTimer` and the dialog's
    /// `show`, `animateTimer` and `waitForInput` only). `ownerWins` is hidden on the JOUST
    /// screen ([`TheJoust::determinize`]).
    pub struct Fields {
        bet_for: bool = "betFor",
        owner_wins: bool = "ownerWins",
        screen: CurScreen = "screen",
    }
}

impl EventClass for TheJoust {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    const HIDDEN_PREROLL: bool = true;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::TheJoust(Fields {
            bet_for: false,
            owner_wins: false,
            screen: CurScreen::Halt,
        })
    }

    /// `TheJoust()` (:34-37): one button (OPTIONS 0).
    fn construct(g: &mut Game) {
        halt_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (HALT), through
    /// the constructor's own builder ([`halt_page`]). The pages after it have the bets or one
    /// button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Halt => halt_page(g),
            CurScreen::Explanation => {
                let dialog = &mut ev_mut(g).dialog;
                dialog.add_option(1, &[BET_AMT, WIN_MURDERER], false);
                dialog.add_option(4, &[BET_AMT, WIN_OWNER], false);
            }
            CurScreen::PreJoust | CurScreen::Joust => ev_mut(g).dialog.add_option(6, &[], false),
            CurScreen::Complete => ev_mut(g).dialog.add_option(7, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    // `update()` (:40-61) after `super.update()`: `joustTimer`/`clangCount`, the three clangs'
    // screen shakes and sounds on `getDeltaTime`: display.

    /// `buttonEffect(buttonPressed)` (:64-126). Sounds, body texts and metrics are display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Halt => {
                let e = ev_mut(g);
                // `OPTIONS[1] + 50 + OPTIONS[2] + 100 + OPTIONS[3]`, `OPTIONS[4] + 50 +
                // OPTIONS[5] + 250 + OPTIONS[3]`
                e.dialog
                    .update_option(0, 1, &[BET_AMT, WIN_MURDERER], false);
                e.dialog.add_option(4, &[BET_AMT, WIN_OWNER], false);
                Self::f_mut(g).screen = CurScreen::Explanation;
            }
            CurScreen::Explanation => {
                Self::f_mut(g).bet_for = button_pressed != 0;
                abstract_player::lose_gold(g, BET_AMT);
                let e = ev_mut(g);
                e.dialog.update_option(0, 6, &[], false);
                e.dialog.clear_remaining_options();
                Self::f_mut(g).screen = CurScreen::PreJoust;
            }
            CurScreen::PreJoust => {
                ev_mut(g).dialog.update_option(0, 6, &[], false);
                let owner_wins = rng!(
                    g,
                    MiscRng.random_boolean_chance(0.3),
                    site!("TheJoust#buttonEffect")
                );
                let f = Self::f_mut(g);
                f.owner_wins = owner_wins;
                f.screen = CurScreen::Joust;
                // joustTimer = 0.01F: display
            }
            CurScreen::Joust => {
                ev_mut(g).dialog.update_option(0, 7, &[], false);
                let (owner_wins, bet_for) = {
                    let f = Self::f(g);
                    (f.owner_wins, f.bet_for)
                };
                if owner_wins {
                    if bet_for {
                        abstract_player::gain_gold(g, WIN_OWNER);
                    }
                } else if !bet_for {
                    abstract_player::gain_gold(g, WIN_MURDERER);
                }
                Self::f_mut(g).screen = CurScreen::Complete;
            }
            CurScreen::Complete => events::open_map(g),
        }
    }

    /// The determinizer's re-roll (`crate::determinize`): on the JOUST screen `ownerWins` is
    /// rolled (:89) and not shown until the next button, so it is drawn again as the PRE_JOUST
    /// button draws it, `miscRng.randomBoolean(0.3F)` on the determinized stream. On every other
    /// screen it is the initialiser (before the roll) or shown (COMPLETE).
    fn determinize(g: &mut Game) {
        if Self::f(g).screen == CurScreen::Joust {
            let owner_wins = rng!(
                g,
                MiscRng.random_boolean_chance(0.3),
                site!("TheJoust#buttonEffect")
            );
            Self::f_mut(g).owner_wins = owner_wins;
        }
    }
}

/// The constructor's button (`TheJoust()`, :36): one (OPTIONS 0). [`TheJoust::construct`]'s and
/// [`TheJoust::relabel`]'s.
fn halt_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(0, &[], false);
}
