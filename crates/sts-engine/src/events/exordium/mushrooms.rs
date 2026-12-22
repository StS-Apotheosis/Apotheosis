//! Java: com/megacrit/cardcrawl/events/exordium/Mushrooms.java — a room event: fight The
//! Mushroom Lair (gold 20-30 on `miscRng` and Odd Mushroom, or a Circlet with one held, as the
//! rewards) or eat them (a 25% heal and a Parasite). A combat event: `enterCombat()` starts the
//! fight here and the room completes after it (track C's end-battle block).

use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::{CardId, EncounterId, EventId, RelicId};
use crate::helpers::monster_helper;
use crate::relics::Relic;
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `Mushrooms`.
pub struct Mushrooms;

/// The generated id the class registers under (`EventId::Mushrooms`).
pub const ID: EventId = EventId::Mushrooms;

crate::java_fields! {
    /// The instance fields (:32-33, :37) in javap order: `fgImg`, `bgImg` (textures, display: the
    /// oracle gate's `UNDECLARED_ALLOWED`) and the class's own `screenNum`.
    pub struct Fields {
        screen_num: i32 = "screenNum",
    }
}

impl EventClass for Mushrooms {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Room;
    const HIDDEN_PREROLL: bool = true;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Mushrooms(Fields { screen_num: 0 })
    }

    /// `Mushrooms()` (:39-47): two buttons ([`intro_page`]), the room's phase EVENT, `hasDialog`,
    /// `hasFocus`.
    fn construct(g: &mut Game) {
        intro_page(g);
        g.room.phase = RoomPhase::Event;
        let e = ev_mut(g);
        e.has_dialog = true;
        e.has_focus = true;
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`intro_page`]). Its heal is read
    /// inline from the max HP (`temp`, :42, kept in no field), which a Fruit Juice drunk on the
    /// page moves: rebuilt from the max HP now, a live value ([`Relabelled::LiveValue`]). The pages
    /// after a button (`screenNum` 1 and 2) have one button each.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 => {
                intro_page(g);
                return Ok(Relabelled::LiveValue);
            }
            1 => ev_mut(g).dialog.add_option(4, &[], false),
            2 => ev_mut(g).dialog.add_option(3, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    /// The determinizer's re-roll (`crate::determinize`): on the page after the first button
    /// (`screenNum` 2, before the fight) The Mushroom Lair is built (:62) with hidden HP rolls:
    /// built again on the determinized `monsterHpRng`. The gold the fight's button pre-adds is
    /// re-rolled by the determinizer (`RewardItem::hidden`).
    fn determinize(g: &mut Game) {
        if Self::f(g).screen_num == 2 && g.room.phase == RoomPhase::Event {
            events::rebuild_hidden_encounter(g, EncounterId::TheMushroomLair);
        }
    }

    // `update()` (:50-55): a second `buttonEffect` check, a no-op after `super.update()`.

    /// `buttonEffect(buttonPressed)` (:58-102) on the class's `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match button_pressed {
            0 => match Self::f(g).screen_num {
                0 => {
                    monster_helper::get_encounter(g, EncounterId::TheMushroomLair);
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 3, &[], false);
                    e.dialog.remove_option(1);
                    Self::f_mut(g).screen_num += 2;
                }
                1 => events::open_map(g),
                2 => {
                    // not a daily run
                    let gold = rng!(
                        g,
                        MiscRng.random_range(20, 30),
                        site!("Mushrooms#buttonEffect")
                    );
                    abstract_room::add_gold_to_rewards(g, gold);
                    // Not Java: the rolled gold is hidden until the reward screen.
                    abstract_room::note_hidden_gold(g, gold, 20, 30);
                    if abstract_player::has_relic(g, RelicId::OddMushroom) {
                        abstract_room::add_relic_object_to_rewards(
                            g,
                            Relic::make_copy(RelicId::Circlet),
                        );
                    } else {
                        abstract_room::add_relic_object_to_rewards(
                            g,
                            Relic::make_copy(RelicId::OddMushroom),
                        );
                    }
                    events::enter_combat(g);
                    g.last_combat_metric_key = Some(EncounterId::TheMushroomLair);
                }
                _ => {}
            },
            1 => {
                let curse = events::new_card(g, CardId::Parasite);
                let heal_amt = (g.player.c.max_hp as f32 * 0.25) as i32;
                abstract_player::heal(g, heal_amt);
                events::obtain_in_effect_list(g, curse);
                let e = ev_mut(g);
                e.dialog.update_option(0, 4, &[], false);
                e.dialog.remove_option(1);
                Self::f_mut(g).screen_num = 1;
            }
            _ => {}
        }
    }
}

/// The constructor's buttons (`Mushrooms()`, :41-43), from the max HP: OPTIONS 0 (fight), 1 with
/// the heal `(int)(maxHealth * 0.25F)` (javap i2f, fmul, f2i) and the Parasite preview (eat).
/// [`Mushrooms::construct`]'s and [`Mushrooms::relabel`]'s.
fn intro_page(g: &mut Game) {
    let temp = (g.player.c.max_hp as f32 * 0.25) as i32;
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[], false);
    d.add_option(1, &[temp], false);
}
