//! Java: com/megacrit/cardcrawl/events/city/BackToBasics.java — Elegance (remove a card through a
//! plain grid polled in `update()`) or Simplicity (upgrade every STARTER_STRIKE and
//! STARTER_DEFEND card that can be upgraded).

use crate::cards::{abstract_card, card_group};
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::CardTags;
use crate::generated::ids::EventId;
use crate::screens::grid_select_screen;

/// `BackToBasics` (`Back to Basics`).
pub struct BackToBasics;

/// The generated id the class registers under (`EventId::BackToBasics`).
pub const ID: EventId = EventId::BackToBasics;

crate::java_enum! {
    /// `BackToBasics.CUR_SCREEN` (:110-113).
    pub enum CurScreen { Intro = "INTRO", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// J:events/city/BackToBasics.java:26-27: `cardsUpgraded` holds the upgraded cards' ids
    /// (for the metrics only, but declared state).
    pub struct Fields {
        screen: CurScreen = "screen",
        cards_upgraded: Vec<&'static str> = "cardsUpgraded",
    }
}

impl EventClass for BackToBasics {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::BackToBasics(Fields {
            screen: CurScreen::Intro,
            cards_upgraded: Vec::new(),
        })
    }

    /// `BackToBasics()` (:29-33): Elegance (OPTIONS 0), Simplicity (1).
    fn construct(g: &mut Game) {
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]). The pages after it and the screens
    /// over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen != CurScreen::Intro {
            return Err("a page not rebuilt here");
        }
        intro_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the COMPLETE page and its one-card
    /// grid.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok((Self::f(g).screen == CurScreen::Complete).then_some((3, Picker::Single)))
    }

    /// `onEnterRoom()` (:36-42): the ambiance sound, then `cardsUpgraded.clear()`.
    fn on_enter_room(g: &mut Game) {
        Self::f_mut(g).cards_upgraded.clear();
    }

    /// `update()` (:45-54) after `super.update()`: a grid selection leaves the master deck (the
    /// `PurgeCardEffect` and the metrics are display) and the selection (`selectedCards.remove(c)`).
    /// No `isScreenUp` test: the room's update does not run under the grid.
    fn update(g: &mut Game) {
        if !g.ui.grid.deck_selected.is_empty() {
            let c = events::deck_selected_uid(g, 0);
            card_group::master_deck_remove_card(g, c);
            g.ui.grid.deck_selected.remove(0);
        }
    }

    /// `buttonEffect(buttonPressed)` (:57-81).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                if button_pressed == 0 {
                    let cards = events::purgeable_without_bottled(g);
                    if !cards.is_empty() {
                        // `open(group, 1, OPTIONS[2], false)`: forTransform false, canCancel
                        // true, forPurge false (J:screens/select/GridCardSelectScreen.java:
                        // 516-522); a plain grid, closed by its pick.
                        grid_select_screen::open_master_deck(
                            g, cards, 1, false, false, true, false,
                        );
                    }
                } else {
                    upgrade_strike_and_defends(g);
                }
                let e = ev_mut(g);
                e.dialog.update_option(0, 3, &[], false);
                e.dialog.clear_remaining_options();
                Self::f_mut(g).screen = CurScreen::Complete;
            }
            CurScreen::Complete => events::open_map(g),
        }
    }
}

/// `upgradeStrikeAndDefends()` (:83-99): every master-deck card tagged STARTER_DEFEND or
/// STARTER_STRIKE (the class's tags, `CardDef::base`) that `canUpgrade()` is upgraded, in deck
/// order, its id added to `cardsUpgraded`. `bottledCardUpgradeCheck` (a bottled relic's
/// description), the `ShowCardBrieflyEffect` of a stat-equivalent copy at an unseeded
/// `MathUtils.random` position and the metrics are display.
fn upgrade_strike_and_defends(g: &mut Game) {
    for i in 0..g.player.master_deck.len() {
        let c = &g.player.master_deck[i];
        let base = &c.def().base;
        if (base.has_tag(CardTags::StarterDefend) || base.has_tag(CardTags::StarterStrike))
            && abstract_card::can_upgrade(c)
        {
            let id = c.id;
            abstract_card::upgrade_in(g, abstract_card::CardAt::Master(i));
            BackToBasics::f_mut(g).cards_upgraded.push(id.java_id());
        }
    }
}

/// The constructor's buttons (`BackToBasics()`, :31-32): Elegance (OPTIONS 0), Simplicity (1).
/// [`BackToBasics::construct`]'s and [`BackToBasics::relabel`]'s.
fn intro_page(g: &mut Game) {
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[], false);
    d.add_option(1, &[], false);
}
