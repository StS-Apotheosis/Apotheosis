//! Java: com/megacrit/cardcrawl/events/exordium/GoldenIdolEvent.java — take the Golden Idol
//! (a Circlet with one held) and then outrun the boulder for an Injury, take its damage
//! (25% of max HP, 35% at A15+) or lose max HP (8%, 10% at A15+, at least 1); or leave.

use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::{self, Creature};
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId, RelicId};
use crate::relics::Relic;
use crate::rooms::abstract_room;

/// `GoldenIdolEvent` (`Golden Idol`).
pub struct GoldenIdolEvent;

/// The generated id the class registers under (`EventId::GoldenIdol`).
pub const ID: EventId = EventId::GoldenIdol;

crate::java_fields! {
    /// The instance fields (:31, :36-38) in javap order: the class's own `screenNum`, `damage`,
    /// `maxHpLoss`, `relicMetric` (the relic taken: the object spawned, so the held relic).
    pub struct Fields {
        screen_num: i32 = "screenNum",
        damage: i32 = "damage",
        max_hp_loss: i32 = "maxHpLoss",
        relic_metric: Option<RelicId> = "relicMetric",
    }
}

impl EventClass for GoldenIdolEvent {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::GoldenIdol(Fields {
            screen_num: 0,
            damage: 0,
            max_hp_loss: 0,
            relic_metric: None,
        })
    }

    /// `GoldenIdolEvent()` (:40-55): two buttons ([`intro_page`]); the damage and max-HP loss by
    /// ascension (`(int)(maxHealth * 0.35F)` and `0.1F`, else `0.25F` and `0.08F`; javap i2f,
    /// fmul, f2i), the loss at least 1.
    fn construct(g: &mut Game) {
        intro_page(g);
        let max_hp = g.player.c.max_hp as f32;
        let (damage, mut max_hp_loss) = if g.ascension_level >= 15 {
            ((max_hp * 0.35) as i32, (max_hp * 0.1) as i32)
        } else {
            ((max_hp * 0.25) as i32, (max_hp * 0.08) as i32)
        };
        if max_hp_loss < 1 {
            max_hp_loss = 1;
        }
        let f = Self::f_mut(g);
        f.damage = damage;
        f.max_hp_loss = max_hp_loss;
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`intro_page`]: no number; the damage
    /// and max-HP loss the next page shows are fields). The boulder's page from those fields; the
    /// page after it has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 => intro_page(g),
            1 => {
                let (damage, loss) = (Self::f(g).damage, Self::f(g).max_hp_loss);
                let dialog = &mut ev_mut(g).dialog;
                dialog.add_option(2, &[], false);
                dialog.add_option(3, &[damage], false);
                dialog.add_option(5, &[loss], false);
            }
            2 => ev_mut(g).dialog.add_option(1, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:58-62): a sound.

    /// `buttonEffect(buttonPressed)` (:65-135) on the class's `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => match button_pressed {
                0 => {
                    let id = if abstract_player::has_relic(g, RelicId::GoldenIdol) {
                        RelicId::Circlet
                    } else {
                        RelicId::GoldenIdol
                    };
                    Self::f_mut(g).relic_metric = Some(id);
                    abstract_room::spawn_relic_and_obtain(g, Relic::make_copy(id));
                    // screen shake, sound: cosmetic
                    let (damage, loss) = {
                        let f = Self::f_mut(g);
                        f.screen_num = 1;
                        (f.damage, f.max_hp_loss)
                    };
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 2, &[], false);
                    e.dialog.update_option(1, 3, &[damage], false);
                    e.dialog.add_option(5, &[loss], false);
                }
                _ => {
                    Self::f_mut(g).screen_num = 2;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.clear_remaining_options();
                }
            },
            1 => match button_pressed {
                0 => {
                    let curse = events::new_card(g, CardId::Injury);
                    events::obtain_in_effect_list(g, curse);
                    Self::f_mut(g).screen_num = 2;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.clear_remaining_options();
                }
                1 => {
                    // `new DamageInfo(null, damage)`: NORMAL damage with no owner.
                    let d = Self::f(g).damage;
                    let mut info = DamageInfo::normal(None, d);
                    abstract_player::damage(g, &mut info);
                    Self::f_mut(g).screen_num = 2;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.clear_remaining_options();
                }
                2 => {
                    let loss = Self::f(g).max_hp_loss;
                    creature::decrease_max_health(g, Creature::Player, loss);
                    Self::f_mut(g).screen_num = 2;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.clear_remaining_options();
                }
                _ => events::open_map(g),
            },
            _ => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`GoldenIdolEvent()`, :42-43): OPTIONS 0 (take, the Golden Idol
/// preview), 1 (leave). [`GoldenIdolEvent::construct`]'s and [`GoldenIdolEvent::relabel`]'s.
fn intro_page(g: &mut Game) {
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[], false);
    d.add_option(1, &[], false);
}
