//! Java: com/megacrit/cardcrawl/events/beyond/MoaiHead.java — give 12.5% of the max HP (18% at
//! A15+, rounded) as max HP for a full heal, the Golden Idol for 333 gold, or leave. `getEvent`
//! offers it only with the Golden Idol or at half HP or less (J:dungeons/AbstractDungeon.java:
//! 2088-2092).

use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{EventId, RelicId};
use crate::num::jround;

/// `MoaiHead` (`The Moai Head`).
pub struct MoaiHead;

/// The generated id the class registers under (`EventId::TheMoaiHead`).
pub const ID: EventId = EventId::TheMoaiHead;

/// `goldAmount` (:21), a static: the Golden Idol's price.
pub const GOLD_AMOUNT: i32 = 333;

crate::java_fields! {
    /// J:events/beyond/MoaiHead.java:20-23 in javap order (the percentages and the gold are
    /// static). `screenNum` is the class's own, shadowing the base field.
    pub struct Fields {
        hp_amt: i32 = "hpAmt",
        screen_num: i32 = "screenNum",
    }
}

impl EventClass for MoaiHead {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::TheMoaiHead(Fields {
            hp_amt: 0,
            screen_num: 0,
        })
    }

    /// `MoaiHead()` (:25-41): `hpAmt = MathUtils.round(maxHealth * 0.18F)` at A15+, else
    /// `* 0.125F` (javap: i2f, fmul, MathUtils.round); the heal (OPTIONS 0 with the max HP
    /// lost), the idol trade (2, or the disabled 3 without the Golden Idol: `isDisabled =
    /// !hasRelic` in both), leave (4).
    fn construct(g: &mut Game) {
        let max_hp = g.player.c.max_hp as f32;
        let hp_amt = if g.ascension_level >= 15 {
            jround(max_hp * 0.18)
        } else {
            jround(max_hp * 0.125)
        };
        Self::f_mut(g).hp_amt = hp_amt;
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]: the field `hpAmt`,
    /// the max HP's at the build, and the relics, which no input of the page can change). The page
    /// after a choice has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 => first_page(g),
            1 => ev_mut(g).dialog.add_option(4, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    /// `buttonEffect(buttonPressed)` (:44-88) on the class's `screenNum`. The body texts, the
    /// screen shake, the sound, the RainingGoldEffect and the metrics are display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                match button_pressed {
                    0 => {
                        // :52-61 the max HP written directly (no `decreaseMaxHealth`): a Java int
                        // difference, the current HP clamped to it, the max floored at 1, then
                        // the player's `heal(maxHealth)`.
                        let hp_amt = Self::f(g).hp_amt;
                        let p = &mut g.player.c;
                        p.max_hp = p.max_hp.wrapping_sub(hp_amt);
                        if p.hp > p.max_hp {
                            p.hp = p.max_hp;
                        }
                        if p.max_hp < 1 {
                            p.max_hp = 1;
                        }
                        let max = g.player.c.max_hp;
                        abstract_player::heal(g, max);
                    }
                    1 => {
                        // `new GoldenIdol()` for the metrics only.
                        abstract_player::lose_relic(g, RelicId::GoldenIdol);
                        abstract_player::gain_gold(g, GOLD_AMOUNT);
                    }
                    _ => {
                        // logMetricIgnored: metrics
                    }
                }
                Self::f_mut(g).screen_num = 1;
                let e = ev_mut(g);
                e.dialog.update_option(0, 4, &[], false);
                e.dialog.clear_remaining_options();
            }
            _ => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`MoaiHead()`, :33-40), from the field `hpAmt` and the relics: the
/// heal (OPTIONS 0 with the max HP lost), the idol trade (2, or the disabled 3 without the Golden
/// Idol: `isDisabled = !hasRelic` in both), leave (4). [`MoaiHead::construct`]'s and
/// [`MoaiHead::relabel`]'s.
fn first_page(g: &mut Game) {
    let hp_amt = MoaiHead::f(g).hp_amt;
    let has_idol = abstract_player::has_relic(g, RelicId::GoldenIdol);
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[hp_amt], false);
    if has_idol {
        d.add_option(2, &[], !has_idol);
    } else {
        d.add_option(3, &[], !has_idol);
    }
    d.add_option(4, &[], false);
}
