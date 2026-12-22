//! Java: com/megacrit/cardcrawl/events/shrines/FountainOfCurseRemoval.java (`Fountain of
//! Cleansing`) — remove every removable, unbottled curse from the master deck, or leave.

use crate::cards::card_group;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::{CardId, EventId};

/// `FountainOfCurseRemoval` (`Fountain of Cleansing`).
pub struct FountainOfCurseRemoval;

/// The generated id the class registers under (`EventId::FountainOfCleansing`).
pub const ID: EventId = EventId::FountainOfCleansing;

crate::java_fields! {
    /// The instance field (:23): the class's own `screenNum`.
    pub struct Fields {
        screen_num: i32 = "screenNum",
    }
}

impl EventClass for FountainOfCurseRemoval {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::FountainOfCleansing(Fields { screen_num: 0 })
    }

    /// `FountainOfCurseRemoval()` (:25-29): the first page ([`first_page`]).
    fn construct(g: &mut Game) {
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]). The page after a
    /// choice has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 => first_page(g),
            1 => ev_mut(g).dialog.add_option(1, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:32-37): music and a sound.

    /// `buttonEffect(buttonPressed)` (:40-80): from the deck's end, every CURSE not in a bottle
    /// (flame or lightning) and not Ascender's Bane, Curse of the Bell or Necronomicurse is
    /// removed (`masterDeck.removeCard`: the card's and the relics' hooks run per card).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                match button_pressed {
                    0 => {
                        Self::f_mut(g).screen_num = 1;
                        let mut i = g.player.master_deck.len() as i32 - 1;
                        while i >= 0 {
                            let (uid, remove) = {
                                let c = &g.player.master_deck[i as usize];
                                (
                                    c.uid,
                                    c.card_type() == CardType::Curse
                                        && !c.in_bottle_flame
                                        && !c.in_bottle_lightning
                                        && !matches!(
                                            c.id,
                                            CardId::AscendersBane
                                                | CardId::CurseOfTheBell
                                                | CardId::Necronomicurse
                                        ),
                                )
                            };
                            if remove {
                                // PurgeCardEffect: display
                                card_group::master_deck_remove_card(g, uid);
                            }
                            i -= 1;
                        }
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 1, &[], false);
                        e.dialog.clear_remaining_options();
                    }
                    _ => {
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 1, &[], false);
                        e.dialog.clear_remaining_options();
                        Self::f_mut(g).screen_num = 1;
                    }
                }
            }
            _ => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`FountainOfCurseRemoval()`, :27-28): OPTIONS 0 and 1.
/// [`FountainOfCurseRemoval::construct`]'s and [`FountainOfCurseRemoval::relabel`]'s.
fn first_page(g: &mut Game) {
    let e = ev_mut(g);
    e.dialog.add_option(0, &[], false);
    e.dialog.add_option(1, &[], false);
}
