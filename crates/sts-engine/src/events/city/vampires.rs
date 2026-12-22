//! Java: com/megacrit/cardcrawl/events/city/Vampires.java — become a vampire for 30% of the max
//! HP (rounded up, at most max HP − 1) or for the Blood Vial: every Strike leaves the master deck
//! and five Bites join it; or refuse.

use crate::cards::card_group;
use crate::characters::abstract_player;
use crate::creature::{self, Creature};
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::CardTags;
use crate::generated::ids::{CardId, EventId, RelicId};
use crate::num::jceil;

/// `Vampires` (`Vampires`).
pub struct Vampires;

/// The generated id the class registers under (`EventId::Vampires`).
pub const ID: EventId = EventId::Vampires;

crate::java_fields! {
    /// J:events/city/Vampires.java:26-29: `bites` holds the Bites' ids (metrics, but declared).
    pub struct Fields {
        max_hp_loss: i32 = "maxHpLoss",
        screen_num: i32 = "screenNum",
        has_vial: bool = "hasVial",
        bites: Vec<&'static str> = "bites",
    }
}

impl EventClass for Vampires {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    /// `bites` is null until the constructor; an empty list stands for it (the constructor
    /// always sets it before anything reads or dumps it).
    fn new_data() -> EventData {
        EventData::Vampires(Fields {
            max_hp_loss: 0,
            screen_num: 0,
            has_vial: false,
            bites: Vec::new(),
        })
    }

    /// `Vampires()` (:31-48): the body (`getVampireText()`: text); `maxHpLoss =
    /// MathUtils.ceil(maxHealth * 0.3F)` (javap: i2f, fmul, MathUtils.ceil), `maxHealth − 1` when
    /// it reaches the max HP; `bites` a new list; `hasVial`; accept (OPTIONS 0 with the loss), the
    /// vial (3, with the Blood Vial's name: text) when held, refuse (2). The Bite previews are
    /// display.
    fn construct(g: &mut Game) {
        let max_hp = g.player.c.max_hp;
        let mut max_hp_loss = jceil(max_hp as f32 * 0.3);
        if max_hp_loss >= max_hp {
            max_hp_loss = max_hp.wrapping_sub(1);
        }
        let has_vial = abstract_player::has_relic(g, RelicId::BloodVial);
        let f = Self::f_mut(g);
        f.max_hp_loss = max_hp_loss;
        f.bites = Vec::with_capacity(5);
        f.has_vial = has_vial;
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]: the fields
    /// `maxHpLoss`, the max HP's at the build, and `hasVial`, the relic's at the build). The page
    /// after a choice has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 => first_page(g),
            1 | 2 => ev_mut(g).dialog.add_option(5, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    /// `buttonEffect(buttonPressed)` (:51-91) on the class's `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                // Button 1 is the vial only when it is held; otherwise it falls through to the
                // refusal (`case 1: if (hasVial) {…return;}` then `default`).
                let has_vial = Self::f(g).has_vial;
                match button_pressed {
                    0 => {
                        // sound, body text: display
                        let loss = Self::f(g).max_hp_loss;
                        creature::decrease_max_health(g, Creature::Player, loss);
                        replace_attacks(g);
                        // logMetricObtainCardsLoseMapHP: metrics
                        Self::f_mut(g).screen_num = 1;
                    }
                    1 if has_vial => {
                        abstract_player::lose_relic(g, RelicId::BloodVial);
                        replace_attacks(g);
                        // logMetricObtainCardsLoseRelic: metrics
                        Self::f_mut(g).screen_num = 1;
                    }
                    _ => {
                        // logMetricIgnored: metrics
                        Self::f_mut(g).screen_num = 2;
                    }
                }
                let e = ev_mut(g);
                e.dialog.update_option(0, 5, &[], false);
                e.dialog.clear_remaining_options();
            }
            _ => events::open_map(g),
        }
    }
}

/// `replaceAttacks()` (:93-108): the master deck walked from its end, every STARTER_STRIKE card
/// removed (`removeCard`; the class's tags, `CardDef::base`); then five `new Bite()`, each
/// obtained through a `ShowCardAndObtainEffect` on `effectList` and its id added to `bites`.
fn replace_attacks(g: &mut Game) {
    let mut i = g.player.master_deck.len();
    while i > 0 {
        i -= 1;
        let c = &g.player.master_deck[i];
        if c.def().base.has_tag(CardTags::StarterStrike) {
            let uid = c.uid;
            card_group::master_deck_remove_card(g, uid);
        }
    }
    for _ in 0..5 {
        let c = events::new_card(g, CardId::Bite);
        events::obtain_in_effect_list(g, c);
        Vampires::f_mut(g).bites.push(CardId::Bite.java_id());
    }
}

/// The constructor's buttons (`Vampires()`, :41-47), from the fields `maxHpLoss` and `hasVial`:
/// accept (OPTIONS 0 with the loss), the vial (3) when held, refuse (2). [`Vampires::construct`]'s
/// and [`Vampires::relabel`]'s.
fn first_page(g: &mut Game) {
    let (max_hp_loss, has_vial) = {
        let f = Vampires::f(g);
        (f.max_hp_loss, f.has_vial)
    };
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[max_hp_loss], false);
    if has_vial {
        d.add_option(3, &[], false);
    }
    d.add_option(2, &[], false);
}
