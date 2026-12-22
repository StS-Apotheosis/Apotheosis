//! Java: com/megacrit/cardcrawl/events/city/Addict.java — buy a random screenless relic for 85
//! gold, steal one (and Shame), or leave.

use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId};
use crate::rooms::abstract_room;

/// `Addict` (`Addict`).
pub struct Addict;

/// The generated id the class registers under (`EventId::Addict`).
pub const ID: EventId = EventId::Addict;

/// `GOLD_COST` (:21).
pub const GOLD_COST: i32 = 85;

crate::java_fields! {
    /// J:events/city/Addict.java:22: the class's own `screenNum` (it shadows the base one).
    pub struct Fields {
        screen_num: i32 = "screenNum",
    }
}

impl EventClass for Addict {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Addict(Fields { screen_num: 0 })
    }

    /// `Addict()` (:24-34): with 85 gold the purchase (OPTIONS 0 with 85), else its disabled
    /// label (2 with 85; `isDisabled = gold < 85` in both); the theft (4, the Shame preview:
    /// display); leave (5).
    fn construct(g: &mut Game) {
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]: the gold, which no
    /// input of the page can change; its branch is also the purchase's disabled flag, which the
    /// reader checks). The page after a choice has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 => first_page(g),
            1 => ev_mut(g).dialog.add_option(5, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    /// `buttonEffect(buttonPressed)` (:37-73) on the class's `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                match button_pressed {
                    0 => {
                        // The body text: display. With less than 85 gold (unreachable: the
                        // button is disabled) only the screen moves on.
                        if g.player.c.gold >= GOLD_COST {
                            // `returnRandomScreenlessRelic(returnRandomRelicTier())`: the tier
                            // first (relicRng), then the pool's head.
                            let tier = abstract_dungeon::return_random_relic_tier(g);
                            let relic = abstract_dungeon::return_random_screenless_relic(g, tier);
                            // logMetricObtainRelicAtCost: metrics
                            abstract_player::lose_gold(g, GOLD_COST);
                            abstract_room::spawn_relic_and_obtain(g, relic);
                            let e = ev_mut(g);
                            e.dialog.update_option(0, 5, &[], false);
                            e.dialog.clear_remaining_options();
                        }
                    }
                    1 => {
                        // `new Shame()`, then the relic, then the obtain effect and the spawn.
                        let card = events::new_card(g, CardId::Shame);
                        let tier = abstract_dungeon::return_random_relic_tier(g);
                        let relic = abstract_dungeon::return_random_screenless_relic(g, tier);
                        // logMetricObtainCardAndRelic: metrics
                        events::obtain_in_effect_list(g, card);
                        abstract_room::spawn_relic_and_obtain(g, relic);
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 5, &[], false);
                        e.dialog.clear_remaining_options();
                    }
                    _ => {
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 5, &[], false);
                        e.dialog.clear_remaining_options();
                        events::open_map(g);
                    }
                }
                Self::f_mut(g).screen_num = 1;
            }
            1 => events::open_map(g),
            _ => {}
        }
    }
}

/// The constructor's buttons (`Addict()`, :25-33), from the gold: with 85 gold the purchase
/// (OPTIONS 0 with 85), else its disabled label (2 with 85; `isDisabled = gold < 85` in both);
/// the theft (4, the Shame preview: display); leave (5). [`Addict::construct`]'s and
/// [`Addict::relabel`]'s.
fn first_page(g: &mut Game) {
    let gold = g.player.c.gold;
    let d = &mut ev_mut(g).dialog;
    if gold >= GOLD_COST {
        d.add_option(0, &[GOLD_COST], gold < GOLD_COST);
    } else {
        d.add_option(2, &[GOLD_COST], gold < GOLD_COST);
    }
    d.add_option(4, &[], false);
    d.add_option(5, &[], false);
}
