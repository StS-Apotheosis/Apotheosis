//! Java: com/megacrit/cardcrawl/events/city/Colosseum.java — a two-fight image event in the
//! second half of TheCity's map (`getEvent`: `currMapNode.y > map.size() / 2`): Colosseum Slavers
//! with no reward (`rewardAllowed = false`), then flee or fight Colosseum Nobs (an elite fight:
//! a rare and an uncommon relic and 100 gold, then the reward screen's Proceed to the map).
//!
//! **The hidden potion roll.** The first fight's end-battle block still runs
//! `addPotionToRewards` (J:rooms/AbstractRoom.java:343-351), moving `blizzardPotionMod` by ±10
//! for an item the player never sees (the reopen clears the rewards): the engine records the
//! roll (`g.know.potion_roll`), the env shows the mod less it and the determinizer draws it again
//! (`crate::know`; the user's convention of 2026-10-06).

use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::{RelicTier, RoomPhase};
use crate::generated::ids::{EncounterId, EventId};
use crate::generated::ui_consts::WIDTH;
use crate::helpers::monster_helper;
use crate::rooms::abstract_room;

/// `Colosseum` (`Colosseum`).
pub struct Colosseum;

/// The generated id the class registers under (`EventId::Colosseum`).
pub const ID: EventId = EventId::Colosseum;

crate::java_enum! {
    /// `Colosseum.CurScreen` (:103-108).
    pub enum CurScreen { Intro = "INTRO", Fight = "FIGHT", Leave = "LEAVE", PostCombat = "POST_COMBAT" }
}

crate::java_fields! {
    /// J:events/city/Colosseum.java:18.
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for Colosseum {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Colosseum(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `Colosseum()` (:20-23): one button (OPTIONS 0).
    fn construct(g: &mut Game) {
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO, before
    /// the fights), through the constructor's own builder ([`intro_page`]). The FIGHT page has one
    /// button, the POST_COMBAT page between the fights two; the LEAVE page (no dialog after the
    /// second fight) is refused.
    const RELABEL: bool = true;

    /// Not Java (the state reader): its first fight's hidden potion roll (`crate::know`) is still
    /// to come at its INTRO and FIGHT pages in phase EVENT (:26-45: the fight button sets
    /// POST_COMBAT before the fight).
    fn hidden_roll_to_come(g: &Game) -> bool {
        g.room.phase == RoomPhase::Event
            && matches!(Self::f(g).screen, CurScreen::Intro | CurScreen::Fight)
    }

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Fight => ev_mut(g).dialog.add_option(1, &[], false),
            CurScreen::PostCombat => {
                let dialog = &mut ev_mut(g).dialog;
                dialog.add_option(2, &[], false);
                dialog.add_option(3, &[], false);
            }
            CurScreen::Leave => return Err("no dialog after the second fight"),
        }
        Ok(Relabelled::Exact)
    }

    /// `buttonEffect(buttonPressed)` (:26-78). The body texts and `logMetric` are display and
    /// metrics.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                if button_pressed == 0 {
                    ev_mut(g).dialog.update_option(0, 1, &[], false);
                    Self::f_mut(g).screen = CurScreen::Fight;
                }
            }
            CurScreen::Fight => {
                // `case 0:` falls through to `default:` (no `break`): the fight, then
                // `clearRemainingOptions()`.
                if button_pressed == 0 {
                    Self::f_mut(g).screen = CurScreen::PostCombat;
                    monster_helper::get_encounter(g, EncounterId::ColosseumSlavers);
                    g.room.rewards.clear();
                    g.room.reward_allowed = false;
                    events::enter_combat_from_image(g);
                    g.last_combat_metric_key = Some(EncounterId::ColosseumSlavers);
                }
                ev_mut(g).dialog.clear_remaining_options();
            }
            CurScreen::PostCombat => {
                g.room.reward_allowed = true;
                if button_pressed == 1 {
                    Self::f_mut(g).screen = CurScreen::Leave;
                    monster_helper::get_encounter(g, EncounterId::ColosseumNobs);
                    g.room.rewards.clear();
                    abstract_room::add_relic_to_rewards(g, RelicTier::Rare);
                    abstract_room::add_relic_to_rewards(g, RelicTier::Uncommon);
                    abstract_room::add_gold_to_rewards(g, 100);
                    g.room.elite_trigger = true;
                    events::enter_combat_from_image(g);
                    g.last_combat_metric_key = Some(EncounterId::ColosseumNobs);
                } else {
                    // "Fled From Nobs"
                    events::open_map(g);
                }
            }
            CurScreen::Leave => events::open_map(g),
        }
    }

    /// `reopen()` (:85-95), which `EventRoom.update` calls once the first fight is over (the
    /// event has no focus, the room is not in COMBAT): unless the screen is LEAVE (after the
    /// Nobs), `resetPlayer()`, the player's `drawX` at a quarter of the width, `preBattlePrep()`
    /// (in the slavers' monster group, which the orphan registry keeps: the arena is not reset,
    /// `abstract_player::pre_battle_prep_keeping_arena`), `enterImageFromCombat()`, then the
    /// buttons: COWARDICE (OPTIONS 2) and VICTORY (3).
    fn reopen(g: &mut Game) {
        if Self::f(g).screen == CurScreen::Leave {
            return;
        }
        abstract_dungeon::reset_player(g);
        g.player.c.draw_x = WIDTH as f32 * 0.25;
        abstract_player::pre_battle_prep_keeping_arena(g);
        events::enter_image_from_combat(g);
        let e = ev_mut(g);
        e.dialog.update_option(0, 2, &[], false);
        e.dialog.add_option(3, &[], false);
    }
}

/// The constructor's button (`Colosseum()`, :22): one (OPTIONS 0). [`Colosseum::construct`]'s
/// and [`Colosseum::relabel`]'s.
fn intro_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(0, &[], false);
}
