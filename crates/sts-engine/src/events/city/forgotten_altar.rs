//! Java: com/megacrit/cardcrawl/events/city/ForgottenAltar.java — offer the Golden Idol for the
//! Bloody Idol (a Circlet if one is held already), shed blood (+5 max HP, then 25% of the max HP
//! as damage; 35% at A15+), or smash the altar (Decay).

use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::{self, Creature};
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId, RelicId};
use crate::num::jround;
use crate::relics::{self, Relic};
use crate::rooms::abstract_room;

/// `ForgottenAltar` (`Forgotten Altar`).
pub struct ForgottenAltar;

/// The generated id the class registers under (`EventId::ForgottenAltar`).
pub const ID: EventId = EventId::ForgottenAltar;

/// `MAX_HP_GAIN` (:34).
pub const MAX_HP_GAIN: i32 = 5;

crate::java_fields! {
    /// J:events/city/ForgottenAltar.java:33 (the percents are static). The class uses the base
    /// `screenNum`, which `showProceedScreen` sets to 99.
    pub struct Fields {
        hp_loss: i32 = "hpLoss",
    }
}

impl EventClass for ForgottenAltar {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::ForgottenAltar(Fields { hp_loss: 0 })
    }

    /// `ForgottenAltar()` (:36-52): the offer (OPTIONS 0 with the Bloody Idol preview) with the
    /// Golden Idol, else its disabled label (1); `hpLoss = MathUtils.round(maxHealth * 0.35F)` at
    /// A15+, `* 0.25F` below (javap: i2f, fmul, MathUtils.round); shed blood (2 with 5 and
    /// `hpLoss`); smash (6 with the Decay preview). The previews are display.
    fn construct(g: &mut Game) {
        let max_hp = g.player.c.max_hp as f32;
        let hp_loss = if g.ascension_level >= 15 {
            jround(max_hp * 0.35)
        } else {
            jround(max_hp * 0.25)
        };
        Self::f_mut(g).hp_loss = hp_loss;
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the base
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]: the relics, which no
    /// input of the page can change, and the field `hpLoss`, the max HP's at the build). The
    /// proceed page (99) has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match events::ev(g).screen_num {
            0 => first_page(g),
            99 => ev_mut(g)
                .dialog
                .add_option(events::PROCEED_LABEL, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:55-59): a sound.

    /// `buttonEffect(buttonPressed)` (:62-92) on the base `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match events::ev(g).screen_num {
            0 => match button_pressed {
                0 => {
                    gain_chalice(g);
                    events::show_proceed_screen(g);
                    // sound: display
                }
                1 => {
                    creature::increase_max_hp(g, Creature::Player, MAX_HP_GAIN, false);
                    // `new DamageInfo(null, hpLoss)`: NORMAL damage with no owner.
                    let d = Self::f(g).hp_loss;
                    let mut info = DamageInfo::normal(None, d);
                    abstract_player::damage(g, &mut info);
                    // sound, metrics: display
                    events::show_proceed_screen(g);
                }
                2 => {
                    // sound, screen shake: display
                    let curse = events::new_card(g, CardId::Decay);
                    events::obtain_in_effect_list(g, curse);
                    events::show_proceed_screen(g);
                }
                _ => {}
            },
            _ => events::open_map(g),
        }
    }
}

/// `gainChalice()` (:94-113): the Golden Idol's index (0 when none: the option is disabled
/// then); with a Bloody Idol held already a Circlet is spawned and obtained; otherwise the Golden
/// Idol's `onUnequip()` and the new Bloody Idol `instantObtain(player, index, false)` in its
/// slot (no `onEquip`). The metrics' relic objects are not state.
fn gain_chalice(g: &mut Game) {
    let mut relic_at_index = 0;
    for (i, r) in g.player.relics.iter().enumerate() {
        if r.id == RelicId::GoldenIdol {
            relic_at_index = i;
            break;
        }
    }
    if abstract_player::has_relic(g, RelicId::BloodyIdol) {
        abstract_room::spawn_relic_and_obtain(g, Relic::make_copy(RelicId::Circlet));
    } else {
        // The content gate of every relic acquisition (`relics::content_gate`):
        // `instantObtain(p, slot, false)` skips it for the SetupOp's sake, so it is applied here,
        // before anything changes (a stop leaves the Golden Idol as it was).
        if !relics::content_gate(g, RelicId::BloodyIdol) {
            return;
        }
        relics::on_unequip(g, relic_at_index);
        let bloody_idol = Relic::make_copy(RelicId::BloodyIdol);
        relics::instant_obtain_at(g, bloody_idol, relic_at_index, false);
    }
}

/// The constructor's buttons (`ForgottenAltar()`, :38-51), from the relics and the field
/// `hpLoss` (computed between the first button and the second, from nothing a button reads):
/// the offer (OPTIONS 0) with the Golden Idol, else its disabled label (1; `isDisabled =
/// !hasRelic` in both); shed blood (2 with 5 and `hpLoss`); smash (6). [`ForgottenAltar::
/// construct`]'s and [`ForgottenAltar::relabel`]'s.
fn first_page(g: &mut Game) {
    let has_idol = abstract_player::has_relic(g, RelicId::GoldenIdol);
    let hp_loss = ForgottenAltar::f(g).hp_loss;
    let d = &mut ev_mut(g).dialog;
    if has_idol {
        d.add_option(0, &[], !has_idol);
    } else {
        d.add_option(1, &[], !has_idol);
    }
    d.add_option(2, &[MAX_HP_GAIN, hp_loss], false);
    d.add_option(6, &[], false);
}
