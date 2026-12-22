//! Java: com/megacrit/cardcrawl/events/exordium/Sssserpent.java (`Liars Game`) — 175 gold (150
//! at A15+) and a Doubt, or leave. The curse is made in the constructor and obtained on the
//! second "agree" screen.

use crate::cards::CardRef;
use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId};

/// `Sssserpent` (`Liars Game`).
pub struct Sssserpent;

/// The generated id the class registers under (`EventId::LiarsGame`).
pub const ID: EventId = EventId::LiarsGame;

crate::java_enum! {
    /// `Sssserpent.CUR_SCREEN` (:92-97).
    pub enum CurScreen { Intro = "INTRO", Agree = "AGREE", Disagree = "DISAGREE", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance fields (:25, :28-29) in javap order (the gold rewards are static).
    pub struct Fields {
        screen: CurScreen = "screen",
        gold_reward: i32 = "goldReward",
        curse: Option<CardRef> = "curse",
    }
}

impl EventClass for Sssserpent {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::LiarsGame(Fields {
            screen: CurScreen::Intro,
            gold_reward: 0,
            curse: None,
        })
    }

    /// `Sssserpent()` (:38-49): the gold by ascension, `curse = new Doubt()`, a preview copy of
    /// the curse (`CardLibrary.getCopy`: its ids) for the first button, the buttons
    /// ([`intro_page`]).
    fn construct(g: &mut Game) {
        let gold = if g.ascension_level >= 15 { 150 } else { 175 };
        Self::f_mut(g).gold_reward = gold;
        let curse = events::new_card(g, CardId::Doubt);
        Self::f_mut(g).curse = Some(curse);
        let _preview = events::new_card(g, CardId::Doubt);
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]: the field `goldReward`; the preview
    /// card is display and is not made again). The AGREE, DISAGREE and COMPLETE pages have one
    /// button each.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Agree => ev_mut(g).dialog.add_option(3, &[], false),
            CurScreen::Disagree | CurScreen::Complete => ev_mut(g).dialog.add_option(4, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:32-36): a sound.

    /// `buttonEffect(buttonPressed)` (:52-80).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                let e = ev_mut(g);
                e.dialog.remove_option(1);
                if button_pressed == 0 {
                    e.dialog.update_option(0, 3, &[], false);
                    Self::f_mut(g).screen = CurScreen::Agree;
                } else {
                    e.dialog.update_option(0, 4, &[], false);
                    Self::f_mut(g).screen = CurScreen::Disagree;
                }
            }
            CurScreen::Agree => {
                if let Some(curse) = Self::f(g).curse {
                    events::obtain_in_effect_list(g, curse);
                }
                // RainingGoldEffect: cosmetic
                let gold = Self::f(g).gold_reward;
                abstract_player::gain_gold(g, gold);
                ev_mut(g).dialog.update_option(0, 4, &[], false);
                Self::f_mut(g).screen = CurScreen::Complete;
            }
            CurScreen::Disagree | CurScreen::Complete => events::open_map(g),
        }
    }

    fn held_cards(g: &Game, visit: &mut dyn FnMut(CardRef)) {
        if let Some(c) = Self::f(g).curse {
            visit(c);
        }
    }
}

/// The constructor's buttons (`Sssserpent()`, :47-48), from the field `goldReward`: OPTIONS 0
/// with the gold (agree; the Doubt preview), 2 (disagree). [`Sssserpent::construct`]'s and
/// [`Sssserpent::relabel`]'s.
fn intro_page(g: &mut Game) {
    let gold = Sssserpent::f(g).gold_reward;
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[gold], false);
    d.add_option(2, &[], false);
}
