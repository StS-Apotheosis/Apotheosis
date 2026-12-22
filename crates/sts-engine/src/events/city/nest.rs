//! Java: com/megacrit/cardcrawl/events/city/Nest.java — after the intro page, steal the cult's
//! gold (99; 50 at A15+) or join it (6 damage and Ritual Dagger).

use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId};

/// `Nest` (`Nest`).
pub struct Nest;

/// The generated id the class registers under (`EventId::Nest`).
pub const ID: EventId = EventId::Nest;

/// `HP_LOSS` (:25).
pub const HP_LOSS: i32 = 6;

crate::java_fields! {
    /// J:events/city/Nest.java:26-27: `goldGain` and the class's own `screenNum`.
    pub struct Fields {
        gold_gain: i32 = "goldGain",
        screen_num: i32 = "screenNum",
    }
}

impl EventClass for Nest {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Nest(Fields {
            gold_gain: 0,
            screen_num: 0,
        })
    }

    /// `Nest()` (:29-37): one button (OPTIONS 5), then `goldGain` 50 at A15+, else 99.
    fn construct(g: &mut Game) {
        first_page(g);
        let gold_gain = if g.ascension_level >= 15 { 50 } else { 99 };
        Self::f_mut(g).gold_gain = gold_gain;
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]). The pages after it
    /// from the fields.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 => first_page(g),
            1 => {
                let gold = Self::f(g).gold_gain;
                let dialog = &mut ev_mut(g).dialog;
                dialog.add_option(2, &[gold], false);
                dialog.add_option(0, &[HP_LOSS], false);
            }
            2 => ev_mut(g).dialog.add_option(4, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    /// `buttonEffect(buttonPressed)` (:40-79) on the class's `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                // Any button: the join option is added (OPTIONS 0 with 6; the Ritual Dagger
                // preview and `markCardAsSeen` are display and profile), then button 0 becomes
                // the theft (2 with the gold).
                let gold_gain = Self::f(g).gold_gain;
                let e = ev_mut(g);
                e.dialog.add_option(0, &[HP_LOSS], false);
                e.dialog.update_option(0, 2, &[gold_gain], false);
                Self::f_mut(g).screen_num = 1;
            }
            1 => match button_pressed {
                0 => {
                    // logMetricGainGold: metrics; RainingGoldEffect: cosmetic
                    Self::f_mut(g).screen_num = 2;
                    let gold_gain = Self::f(g).gold_gain;
                    abstract_player::gain_gold(g, gold_gain);
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 4, &[], false);
                    e.dialog.clear_remaining_options();
                }
                1 => {
                    let c = events::new_card(g, CardId::RitualDagger);
                    // logMetricObtainCardAndDamage: metrics
                    // `new DamageInfo(null, 6)`: NORMAL damage with no owner.
                    let mut info = DamageInfo::normal(None, HP_LOSS);
                    abstract_player::damage(g, &mut info);
                    events::obtain_in_effect_list(g, c);
                    Self::f_mut(g).screen_num = 2;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 4, &[], false);
                    e.dialog.clear_remaining_options();
                }
                _ => {}
            },
            _ => events::open_map(g),
        }
    }
}

/// The constructor's button (`Nest()`, :31): one (OPTIONS 5). [`Nest::construct`]'s and
/// [`Nest::relabel`]'s.
fn first_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(5, &[], false);
}
