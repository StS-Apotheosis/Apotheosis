//! Java: com/megacrit/cardcrawl/events/beyond/MysteriousSphere.java — a room event (the room
//! dialog): open the sphere and fight 2 Orb Walkers for 45-55 gold (`miscRng`) and a rare
//! screenless relic, then the reward screen's Proceed to the map (`ui::proceed_button`, the combat
//! events' exits); or leave.
//!
//! The constructor builds the fight's group (`MonsterHelper.getEncounter("2 Orb Walkers")`):
//! the group's HP is rolled there (`monsterHpRng`) and shown only when the fight starts; the gold
//! and the relic are added to the room's rewards at the fight's click and shown only on the
//! reward screen. The determinizer draws all three again (`crate::determinize`, M5 track R entry
//! 3): the group through this class's `determinize` hook while the pages are up, the gold and the
//! relic through their `RewardItem::hidden` marks.

use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::{RelicTier, RoomPhase};
use crate::generated::ids::{EncounterId, EventId};
use crate::helpers::monster_helper;
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `MysteriousSphere` (`Mysterious Sphere`).
pub struct MysteriousSphere;

/// The generated id the class registers under (`EventId::MysteriousSphere`).
pub const ID: EventId = EventId::MysteriousSphere;

crate::java_enum! {
    /// `MysteriousSphere.CurScreen` (:91-95).
    pub enum CurScreen { Intro = "INTRO", PreCombat = "PRE_COMBAT", End = "END" }
}

crate::java_fields! {
    /// J:events/beyond/MysteriousSphere.java:20 (the texts are static).
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for MysteriousSphere {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Room;
    const HIDDEN_PREROLL: bool = true;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::MysteriousSphere(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `MysteriousSphere()` (:22-30): the image and the body (display); open (OPTIONS 0), leave
    /// (1); `hasDialog`, `hasFocus`; the room's group `getEncounter("2 Orb Walkers")`.
    fn construct(g: &mut Game) {
        intro_page(g);
        let e = ev_mut(g);
        e.has_dialog = true;
        e.has_focus = true;
        monster_helper::get_encounter(g, EncounterId::OrbWalkers2);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO, the
    /// room dialog with the Orb Walkers built and hidden), through the constructor's own builder
    /// ([`intro_page`]). The PRE_COMBAT and END pages have one button each.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::PreCombat => ev_mut(g).dialog.add_option(2, &[], false),
            CurScreen::End => ev_mut(g).dialog.add_option(1, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    /// The determinizer's re-roll (`crate::determinize`): while the event's pages are up (the
    /// room's phase EVENT, before the fight) the constructor's 2 Orb Walkers are built again on
    /// the determinized `monsterHpRng` (their HP rolls are hidden until the fight shows them).
    fn determinize(g: &mut Game) {
        if g.room.phase == RoomPhase::Event {
            events::rebuild_hidden_encounter(g, EncounterId::OrbWalkers2);
        }
    }

    // `update()` (:33-38): a second `buttonEffect` check after `super.update()`, a no-op once the
    // base consumed the press (`getSelectedOption()` sets `waitForInput` again).

    /// `buttonEffect(buttonPressed)` (:41-82). The body texts and the image are display; the
    /// metrics are metrics.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => match button_pressed {
                0 => {
                    Self::f_mut(g).screen = CurScreen::PreCombat;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 2, &[], false);
                    e.dialog.clear_remaining_options();
                }
                1 => {
                    Self::f_mut(g).screen = CurScreen::End;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.clear_remaining_options();
                }
                _ => {}
            },
            CurScreen::PreCombat => {
                // not a daily run: `addGoldToRewards(miscRng.random(45, 55))`
                let gold = rng!(
                    g,
                    MiscRng.random_range(45, 55),
                    site!("MysteriousSphere#buttonEffect")
                );
                abstract_room::add_gold_to_rewards(g, gold);
                // Not Java: the rolled gold is hidden until the reward screen.
                abstract_room::note_hidden_gold(g, gold, 45, 55);
                // `addRelicToRewards(returnRandomScreenlessRelic(RARE))`, the draw marked hidden.
                abstract_room::add_screenless_relic_to_rewards(g, RelicTier::Rare);
                events::enter_combat(g);
                g.last_combat_metric_key = Some(EncounterId::OrbWalkers2);
            }
            CurScreen::End => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`MysteriousSphere()`, :25-26): open (OPTIONS 0), leave (1).
/// [`MysteriousSphere::construct`]'s and [`MysteriousSphere::relabel`]'s.
fn intro_page(g: &mut Game) {
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[], false);
    d.add_option(1, &[], false);
}
