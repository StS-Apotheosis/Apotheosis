//! Java: com/megacrit/cardcrawl/events/beyond/WindingHalls.java — after a first page: take
//! 12.5% of the max HP (18% at A15+) as damage for two Madness, heal 25% (20% at A15+) for a
//! Writhe, or lose 5% of the max HP (all rounded).

use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::{self, Creature};
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId};
use crate::num::jround;

/// `WindingHalls` (`Winding Halls`).
pub struct WindingHalls;

/// The generated id the class registers under (`EventId::WindingHalls`).
pub const ID: EventId = EventId::WindingHalls;

crate::java_fields! {
    /// J:events/beyond/WindingHalls.java:30-37 in javap order (the percentages are static).
    /// `screenNum` is the class's own, shadowing the base field.
    pub struct Fields {
        hp_amt: i32 = "hpAmt",
        heal_amt: i32 = "healAmt",
        max_hp_amt: i32 = "maxHPAmt",
        screen_num: i32 = "screenNum",
    }
}

impl EventClass for WindingHalls {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::WindingHalls(Fields {
            hp_amt: 0,
            heal_amt: 0,
            max_hp_amt: 0,
            screen_num: 0,
        })
    }

    /// `WindingHalls()` (:39-51): `hpAmt` and `healAmt` `MathUtils.round(maxHealth * 0.18F)` and
    /// `* 0.2F` at A15+, else `* 0.125F` and `* 0.25F`; `maxHPAmt` `* 0.05F` (javap: i2f, fmul,
    /// MathUtils.round, each); one button (OPTIONS 0).
    fn construct(g: &mut Game) {
        let max_hp = g.player.c.max_hp as f32;
        let (hp_amt, heal_amt) = if g.ascension_level >= 15 {
            (jround(max_hp * 0.18), jround(max_hp * 0.2))
        } else {
            (jround(max_hp * 0.125), jround(max_hp * 0.25))
        };
        let max_hp_amt = jround(max_hp * 0.05);
        let f = Self::f_mut(g);
        f.hp_amt = hp_amt;
        f.heal_amt = heal_amt;
        f.max_hp_amt = max_hp_amt;
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]). The choice's numbers
    /// are the fields; the page after it has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 => first_page(g),
            1 => {
                let f = Self::f(g);
                let (hp, heal, max_hp) = (f.hp_amt, f.heal_amt, f.max_hp_amt);
                let dialog = &mut ev_mut(g).dialog;
                dialog.add_option(1, &[hp], false);
                dialog.add_option(3, &[heal], false);
                dialog.add_option(6, &[max_hp], false);
            }
            2 => ev_mut(g).dialog.add_option(4, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:54-58): a sound.

    /// `buttonEffect(buttonPressed)` (:61-113) on the class's `screenNum`. The body texts, the
    /// sounds, the screen shake and the metrics are display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                // :65-68 the three choices: the damage (OPTIONS 1 with it; the Madness preview
                // is display), the heal (3 with it; the Writhe preview) and the max HP (6 with
                // it).
                Self::f_mut(g).screen_num = 1;
                let f = Self::f(g);
                let (hp_amt, heal_amt, max_hp_amt) = (f.hp_amt, f.heal_amt, f.max_hp_amt);
                let e = ev_mut(g);
                e.dialog.update_option(0, 1, &[hp_amt], false);
                e.dialog.add_option(3, &[heal_amt], false);
                e.dialog.add_option(6, &[max_hp_amt], false);
            }
            1 => match button_pressed {
                0 => {
                    // `player.damage(new DamageInfo(null, hpAmt))`: NORMAL damage, no owner.
                    let hp_amt = Self::f(g).hp_amt;
                    let mut info = DamageInfo::normal(None, hp_amt);
                    abstract_player::damage(g, &mut info);
                    for _ in 0..2 {
                        let c = events::new_card(g, CardId::Madness);
                        events::obtain_in_effect_list(g, c);
                    }
                    Self::f_mut(g).screen_num = 2;
                    proceed(g);
                }
                1 => {
                    let heal_amt = Self::f(g).heal_amt;
                    abstract_player::heal(g, heal_amt);
                    let c = events::new_card(g, CardId::Writhe);
                    events::obtain_in_effect_list(g, c);
                    Self::f_mut(g).screen_num = 2;
                    proceed(g);
                }
                2 => {
                    Self::f_mut(g).screen_num = 2;
                    let max_hp_amt = Self::f(g).max_hp_amt;
                    creature::decrease_max_health(g, Creature::Player, max_hp_amt);
                    proceed(g);
                }
                _ => {}
            },
            _ => events::open_map(g),
        }
    }
}

/// `updateDialogOption(0, OPTIONS[4])` and `clearRemainingOptions()`: the last page's one button.
fn proceed(g: &mut Game) {
    let e = ev_mut(g);
    e.dialog.update_option(0, 4, &[], false);
    e.dialog.clear_remaining_options();
}

/// The constructor's button (`WindingHalls()`, :50): one (OPTIONS 0). [`WindingHalls::
/// construct`]'s and [`WindingHalls::relabel`]'s.
fn first_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(0, &[], false);
}
