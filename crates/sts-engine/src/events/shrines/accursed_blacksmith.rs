//! Java: com/megacrit/cardcrawl/events/shrines/AccursedBlacksmith.java — forge (an upgrade
//! through a grid polled in `update()`), rummage (Pain and Warped Tongs), or leave.

use crate::cards::{abstract_card, card_group};
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId, RelicId};
use crate::relics::Relic;
use crate::rooms::abstract_room;
use crate::screens::grid_select_screen;

/// `AccursedBlacksmith`.
pub struct AccursedBlacksmith;

/// The generated id the class registers under (`EventId::AccursedBlacksmith`).
pub const ID: EventId = EventId::AccursedBlacksmith;

crate::java_fields! {
    /// The instance fields (:27-28) in javap order, with the class's own `screenNum`.
    pub struct Fields {
        screen_num: i32 = "screenNum",
        pick_card: bool = "pickCard",
    }
}

impl EventClass for AccursedBlacksmith {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::AccursedBlacksmith(Fields {
            screen_num: 0,
            pick_card: false,
        })
    }

    /// `AccursedBlacksmith()` (:30-40): the first page ([`first_page`]).
    fn construct(g: &mut Game) {
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]: the master deck,
    /// which no input of the page can change). The pages after it and the screens over them are
    /// [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen_num != 0 {
            return Err("a page not rebuilt here");
        }
        first_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the last page and its upgrade grid.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        let f = Self::f(g);
        let picker = if f.pick_card {
            Picker::Upgrade
        } else {
            Picker::Closed
        };
        Ok((f.screen_num == 2).then_some((2, picker)))
    }

    // `onEnterRoom()` (:43-47): a sound.

    /// `update()` (:50-62) after `super.update()`: the forge's pick upgrades the card (the brief
    /// show, the shine and `bottledCardUpgradeCheck` are display).
    fn update(g: &mut Game) {
        if Self::f(g).pick_card && !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() {
            let c = crate::events::deck_selected_uid(g, 0);
            if let Some(i) = card_group::master_card_index(g, c) {
                abstract_card::upgrade_in(g, abstract_card::CardAt::Master(i));
            }
            g.ui.grid.deck_selected.clear();
            Self::f_mut(g).pick_card = false;
        }
    }

    /// `buttonEffect(buttonPressed)` (:65-97) on the class's `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                match button_pressed {
                    0 => {
                        Self::f_mut(g).pick_card = true;
                        let cards = card_group::master_deck_upgradable(g);
                        grid_select_screen::open_master_deck(
                            g, cards, 1, true, false, false, false,
                        );
                        Self::f_mut(g).screen_num = 2;
                        ev_mut(g).dialog.update_option(0, 2, &[], false);
                    }
                    1 => {
                        Self::f_mut(g).screen_num = 2;
                        let curse = events::new_card(g, CardId::Pain);
                        events::obtain_in_effect_list(g, curse);
                        abstract_room::spawn_relic_and_obtain(
                            g,
                            Relic::make_copy(RelicId::WarpedTongs),
                        );
                        ev_mut(g).dialog.update_option(0, 2, &[], false);
                    }
                    2 => {
                        Self::f_mut(g).screen_num = 2;
                        ev_mut(g).dialog.update_option(0, 2, &[], false);
                    }
                    _ => {}
                }
                ev_mut(g).dialog.clear_remaining_options();
            }
            _ => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`AccursedBlacksmith()`, :32-39), from the master deck: forge
/// (OPTIONS 0; the disabled 4 without an upgradable card), rummage (1, with the Pain and Warped
/// Tongs previews), leave (2). [`AccursedBlacksmith::construct`]'s and
/// [`AccursedBlacksmith::relabel`]'s.
fn first_page(g: &mut Game) {
    let has_upgradable = card_group::master_has_upgradable_cards(g);
    let e = ev_mut(g);
    if has_upgradable {
        e.dialog.add_option(0, &[], false);
    } else {
        e.dialog.add_option(4, &[], true);
    }
    e.dialog.add_option(1, &[], false);
    e.dialog.add_option(2, &[], false);
}
