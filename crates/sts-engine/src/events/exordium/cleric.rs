//! Java: com/megacrit/cardcrawl/events/exordium/Cleric.java — a heal for 35 gold, a card removal
//! for 50 (75 at A15+) through a purge grid polled in `update()`, or leave.

use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::screens::grid_select_screen;
use crate::{cards::card_group, cme_guard};

/// `Cleric` (`The Cleric`).
pub struct Cleric;

/// The generated id the class registers under (`EventId::TheCleric`).
pub const ID: EventId = EventId::TheCleric;

/// `HEAL_COST` (:19).
pub const HEAL_COST: i32 = 35;

crate::java_fields! {
    /// The instance fields (:22, :28) in javap order (the costs and `HEAL_AMT` are static). The
    /// class uses the base `screenNum`.
    pub struct Fields {
        purify_cost: i32 = "purifyCost",
        heal_amt: i32 = "healAmt",
    }
}

impl EventClass for Cleric {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::TheCleric(Fields {
            purify_cost: 0,
            heal_amt: 0,
        })
    }

    /// `Cleric()` (:30-53): the purify cost by ascension; with 35 gold the heal option shows its
    /// amount (`(int)(maxHealth * 0.25F)`; javap i2f, fmul, f2i), else the disabled 35-gold
    /// label; the purify option with its cost (disabled below it) when the player has 50 gold,
    /// else the disabled label; then leave.
    fn construct(g: &mut Game) {
        let purify_cost = if g.ascension_level >= 15 { 75 } else { 50 };
        Self::f_mut(g).purify_cost = purify_cost;
        if g.player.c.gold >= 35 {
            Self::f_mut(g).heal_amt = (g.player.c.max_hp as f32 * 0.25) as i32;
        }
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the base
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]: the gold, which no
    /// input of the page can change, and the fields; `healAmt` is the max HP's at the build, so a
    /// Fruit Juice drunk on the page since does not move it). The pages after it and the screens
    /// over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if events::ev(g).screen_num != 0 {
            return Err("a page not rebuilt here");
        }
        first_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the page after a choice, the purge
    /// grid over it or not.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok((events::ev(g).screen_num == 99).then_some((events::PROCEED_LABEL, Picker::Purge)))
    }

    /// `update()` (:56-65) after `super.update()`: a grid selection removes the card from the
    /// master deck (the purge effect is cosmetic) and leaves the selection.
    fn update(g: &mut Game) {
        if !g.ui.grid.deck_selected.is_empty() {
            let c = crate::events::deck_selected_uid(g, 0);
            card_group::master_deck_remove_card(g, c);
            g.ui.grid.deck_selected.remove(0); // selectedCards.remove(c)
        }
    }

    /// `buttonEffect(buttonPressed)` (:68-103) on the base `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match events::ev(g).screen_num {
            0 => match button_pressed {
                0 => {
                    abstract_player::lose_gold(g, 35);
                    let amt = Self::f(g).heal_amt;
                    abstract_player::heal(g, amt);
                    events::show_proceed_screen(g);
                }
                1 => {
                    let cards = events::purgeable_without_bottled(g);
                    if !cards.is_empty() {
                        let cost = Self::f(g).purify_cost;
                        abstract_player::lose_gold(g, cost);
                        grid_select_screen::open_master_deck(
                            g, cards, 1, false, false, false, true,
                        );
                    }
                    events::show_proceed_screen(g);
                }
                _ => events::show_proceed_screen(g),
            },
            _ => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`Cleric()`, :37-52), from the gold and the fields `healAmt` and
/// `purifyCost`: with 35 gold the heal option shows its amount, else the disabled 35-gold label;
/// the purify option with its cost (disabled below it) when the player has 50 gold, else the
/// disabled label; then leave. [`Cleric::construct`]'s and [`Cleric::relabel`]'s.
fn first_page(g: &mut Game) {
    let gold = g.player.c.gold;
    let Fields {
        purify_cost,
        heal_amt,
    } = *Cleric::f(g);
    let d = &mut ev_mut(g).dialog;
    if gold >= 35 {
        d.add_option(0, &[heal_amt], gold < 35);
    } else {
        d.add_option(1, &[35], gold < 35);
    }
    if gold >= 50 {
        d.add_option(3, &[purify_cost], gold < purify_cost);
    } else {
        d.add_option(5, &[], gold < purify_cost);
    }
    d.add_option(6, &[], false);
}

// A `cme_guard!` import is unused here; the loops of this class are Java indexed loops.
#[allow(unused_imports)]
use cme_guard as _cme_guard;
