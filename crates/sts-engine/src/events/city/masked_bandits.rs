//! Java: com/megacrit/cardcrawl/events/city/MaskedBandits.java — a room event: pay the bandits
//! every coin (three more pages, then the map) or fight them (Masked Bandits: Pointy, Romeo and
//! Bear, built by the constructor; the rewards 25-35 gold on `miscRng` and Red Mask, a Circlet
//! with one held). A combat event: `enterCombat()` starts the fight here and the reward screen's
//! Proceed opens the map (`ProceedButton`'s `instanceof` list).

use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::{EncounterId, EventId, RelicId};
use crate::helpers::monster_helper;
use crate::relics::Relic;
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `MaskedBandits` (`Masked Bandits`).
pub struct MaskedBandits;

/// The generated id the class registers under (`EventId::MaskedBandits`).
pub const ID: EventId = EventId::MaskedBandits;

crate::java_enum! {
    /// `MaskedBandits.CurScreen` (:121-127).
    pub enum CurScreen { Intro = "INTRO", Paid1 = "PAID_1", Paid2 = "PAID_2", Paid3 = "PAID_3", End = "END" }
}

crate::java_fields! {
    /// J:events/city/MaskedBandits.java:25.
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for MaskedBandits {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Room;
    const HIDDEN_PREROLL: bool = true;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::MaskedBandits(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `MaskedBandits()` (:27-34): the body (text); pay (OPTIONS 0), fight (1); `hasDialog`,
    /// `hasFocus`; the room's monsters `MonsterHelper.getEncounter("Masked Bandits")`: the three
    /// bandits built now, their HP on `monsterHpRng` (Pointy's `setHp(30)` draws too), hidden
    /// until the fight (the env shows no monster out of combat; [`MaskedBandits::determinize`]).
    fn construct(g: &mut Game) {
        intro_page(g);
        let e = ev_mut(g);
        e.has_dialog = true;
        e.has_focus = true;
        monster_helper::get_encounter(g, EncounterId::MaskedBandits);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO, the
    /// room dialog with the bandits built and hidden), through the constructor's own builder
    /// ([`intro_page`]). The PAID pages have one button each.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Paid1 | CurScreen::Paid2 => ev_mut(g).dialog.add_option(2, &[], false),
            CurScreen::Paid3 | CurScreen::End => ev_mut(g).dialog.add_option(3, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    // `update()` (:37-42): a second `buttonEffect` check, a no-op after `super.update()` consumed
    // the press (`RoomEventDialog.waitForInput` is true again).

    /// `buttonEffect(buttonPressed)` (:45-96). The body texts and metrics are display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => match button_pressed {
                0 => {
                    // stealGold() (:98-109): a GOLD_JINGLE and one GainPennyEffect per coin from
                    // the player to `monsters.getRandomMonster()` (an unseeded MathUtils pick),
                    // which pays that monster's `gold`, never read: display.
                    let gold = g.player.c.gold;
                    abstract_player::lose_gold(g, gold);
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 2, &[], false);
                    e.dialog.clear_remaining_options();
                    Self::f_mut(g).screen = CurScreen::Paid1;
                }
                1 => {
                    // logMetric: metrics. Not a daily run: miscRng.random(25, 35).
                    let gold = rng!(
                        g,
                        MiscRng.random_range(25, 35),
                        site!("MaskedBandits#buttonEffect")
                    );
                    abstract_room::add_gold_to_rewards(g, gold);
                    // Not Java: the roll is hidden until the reward screen (the determinizer's).
                    abstract_room::note_hidden_gold(g, gold, 25, 35);
                    let relic = if abstract_player::has_relic(g, RelicId::RedMask) {
                        RelicId::Circlet
                    } else {
                        RelicId::RedMask
                    };
                    abstract_room::add_relic_object_to_rewards(g, Relic::make_copy(relic));
                    events::enter_combat(g);
                    g.last_combat_metric_key = Some(EncounterId::MaskedBandits);
                }
                _ => {}
            },
            CurScreen::Paid1 => {
                Self::f_mut(g).screen = CurScreen::Paid2;
                ev_mut(g).dialog.update_option(0, 2, &[], false);
            }
            CurScreen::Paid2 => {
                Self::f_mut(g).screen = CurScreen::Paid3;
                ev_mut(g).dialog.update_option(0, 3, &[], false);
            }
            CurScreen::Paid3 => {
                ev_mut(g).dialog.update_option(0, 3, &[], false);
                Self::f_mut(g).screen = CurScreen::End;
                events::open_map(g);
            }
            CurScreen::End => events::open_map(g),
        }
    }

    /// The determinizer's re-roll (`crate::determinize`): before the fight (the room still in its
    /// EVENT phase) the bandits the constructor built are hidden, their HP rolled on
    /// `monsterHpRng` at the room's entry, so the group is built again by the same
    /// `getEncounter("Masked Bandits")` on the determinized `monsterHpRng`
    /// ([`events::rebuild_hidden_encounter`]; the constructor's draws are the floor's first, so
    /// this is the real game's roll with seed `S_D`). Once the fight started the bandits are
    /// public; after it they are dead. The fight's gold roll is marked hidden at the fight button
    /// ([`abstract_room::note_hidden_gold`]) and drawn again by the determinizer itself.
    fn determinize(g: &mut Game) {
        if g.room.phase == RoomPhase::Event {
            events::rebuild_hidden_encounter(g, EncounterId::MaskedBandits);
        }
    }
}

/// The constructor's buttons (`MaskedBandits()`, :29-30): pay (OPTIONS 0), fight (1).
/// [`MaskedBandits::construct`]'s and [`MaskedBandits::relabel`]'s.
fn intro_page(g: &mut Game) {
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[], false);
    d.add_option(1, &[], false);
}
