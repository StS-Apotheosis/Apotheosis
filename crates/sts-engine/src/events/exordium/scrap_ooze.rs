//! Java: com/megacrit/cardcrawl/events/exordium/ScrapOoze.java — reach in for 3 damage (5 at
//! A15+) with a 25% chance (+10 per failure, the damage +1) of a random screenless relic on
//! `miscRng`, or leave.

use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `ScrapOoze`.
pub struct ScrapOoze;

/// The generated id the class registers under (`EventId::ScrapOoze`).
pub const ID: EventId = EventId::ScrapOoze;

crate::java_fields! {
    /// The instance fields (:21-24) in javap order, with the class's own `screenNum`.
    pub struct Fields {
        relic_obtain_chance: i32 = "relicObtainChance",
        dmg: i32 = "dmg",
        total_damage_dealt: i32 = "totalDamageDealt",
        screen_num: i32 = "screenNum",
    }
}

impl EventClass for ScrapOoze {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::ScrapOoze(Fields {
            relic_obtain_chance: 25,
            dmg: 3,
            total_damage_dealt: 0,
            screen_num: 0,
        })
    }

    /// `ScrapOoze()` (:30-38): the damage by ascension; two buttons ([`intro_page`]).
    fn construct(g: &mut Game) {
        if g.ascension_level >= 15 {
            Self::f_mut(g).dmg = 5;
        }
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0 with no reach made), through the constructor's own builder ([`intro_page`]:
    /// the fields `dmg` and `relicObtainChance`). The reach again after a failed one (`screenNum` 0
    /// with `totalDamageDealt` > 0, OPTIONS 4, :67-70) from the same fields; `screenNum` 1 has one
    /// button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 if Self::f(g).total_damage_dealt == 0 => intro_page(g),
            0 => {
                let (dmg, chance) = (Self::f(g).dmg, Self::f(g).relic_obtain_chance);
                let dialog = &mut ev_mut(g).dialog;
                dialog.add_option(4, &[dmg, chance], false);
                dialog.add_option(3, &[], false);
            }
            1 => ev_mut(g).dialog.add_option(3, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:41-45): a sound.

    /// `buttonEffect(buttonPressed)` (:48-88) on the class's `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => match button_pressed {
                0 => {
                    let dmg = Self::f(g).dmg;
                    let mut info = DamageInfo::normal(None, dmg);
                    abstract_player::damage(g, &mut info);
                    // ATTACK_POISON: cosmetic
                    {
                        let f = Self::f_mut(g);
                        f.total_damage_dealt = f.total_damage_dealt.wrapping_add(dmg);
                    }
                    let random = rng!(
                        g,
                        MiscRng.random_range(0, 99),
                        site!("ScrapOoze#buttonEffect")
                    );
                    if random >= 99 - Self::f(g).relic_obtain_chance {
                        let tier = abstract_dungeon::return_random_relic_tier(g);
                        let r = abstract_dungeon::return_random_screenless_relic(g, tier);
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 3, &[], false);
                        e.dialog.remove_option(1);
                        Self::f_mut(g).screen_num = 1;
                        abstract_room::spawn_relic_and_obtain(g, r);
                    } else {
                        let (dmg, chance) = {
                            let f = Self::f_mut(g);
                            f.relic_obtain_chance = f.relic_obtain_chance.wrapping_add(10);
                            f.dmg = f.dmg.wrapping_add(1);
                            (f.dmg, f.relic_obtain_chance)
                        };
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 4, &[dmg, chance], false);
                        e.dialog.update_option(1, 3, &[], false);
                    }
                }
                1 => {
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 3, &[], false);
                    e.dialog.remove_option(1);
                    Self::f_mut(g).screen_num = 1;
                }
                _ => {}
            },
            1 => events::open_map(g),
            _ => {}
        }
    }
}

/// The constructor's buttons (`ScrapOoze()`, :36-37), from the fields `dmg` and
/// `relicObtainChance`: OPTIONS 0 with the damage and the chance (reach in), 3 (leave).
/// [`ScrapOoze::construct`]'s and [`ScrapOoze::relabel`]'s.
fn intro_page(g: &mut Game) {
    let Fields {
        relic_obtain_chance,
        dmg,
        ..
    } = *ScrapOoze::f(g);
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[dmg, relic_obtain_chance], false);
    d.add_option(3, &[], false);
}
