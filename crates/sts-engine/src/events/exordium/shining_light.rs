//! Java: com/megacrit/cardcrawl/events/exordium/ShiningLight.java — enter the light for 20%
//! (30% at A15+) of the max HP in damage and two random upgrades (`miscRng`), or leave.

use crate::cards::abstract_card;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::events::{self, EventClass, EventData, EventType, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::num::jround;
use crate::rng::{JavaUtilRandom, java_shuffle};
use crate::{cards::card_group, rng, site};

/// `ShiningLight`.
pub struct ShiningLight;

/// The generated id the class registers under (`EventId::ShiningLight`).
pub const ID: EventId = EventId::ShiningLight;

crate::java_enum! {
    /// `ShiningLight.CUR_SCREEN` (:137-140).
    pub enum CurScreen { Intro = "INTRO", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance fields (:30, :33) in javap order.
    pub struct Fields {
        damage: i32 = "damage",
        screen: CurScreen = "screen",
    }
}

impl EventClass for ShiningLight {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::ShiningLight(Fields {
            damage: 0,
            screen: CurScreen::Intro,
        })
    }

    /// `ShiningLight()` (:35-50): `damage = MathUtils.round(maxHealth * 0.3F)` (0.2F below A15;
    /// javap i2f, fmul, MathUtils.round); the enter button (OPTIONS 0 with the damage) or its
    /// disabled form (3) without an upgradable card; leave (2).
    fn construct(g: &mut Game) {
        let max_hp = g.player.c.max_hp as f32;
        let damage = if g.ascension_level >= 15 {
            jround(max_hp * 0.3)
        } else {
            jround(max_hp * 0.2)
        };
        Self::f_mut(g).damage = damage;
        let has_upgradable = card_group::master_has_upgradable_cards(g);
        let e = ev_mut(g);
        if has_upgradable {
            e.dialog.add_option(0, &[damage], false);
        } else {
            e.dialog.add_option(3, &[], true);
        }
        e.dialog.add_option(2, &[], false);
    }

    // `onEnterRoom()` (:53-57): a sound.

    /// `buttonEffect(buttonPressed)` (:60-83).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                let e = ev_mut(g);
                e.dialog.remove_option(1);
                e.dialog.update_option(0, 2, &[], false);
                Self::f_mut(g).screen = CurScreen::Complete;
                if button_pressed == 0 {
                    let d = Self::f(g).damage;
                    let mut info = DamageInfo::normal(Some(Creature::Player), d);
                    abstract_player::damage(g, &mut info);
                    // FlashAtkImgEffect: cosmetic
                    upgrade_cards(g);
                }
            }
            CurScreen::Complete => events::open_map(g),
        }
    }
}

/// `upgradeCards()` (:85-126): the upgradable master-deck cards shuffled with
/// `new Random(miscRng.randomLong())`; the first one or two upgraded (the shine, the brief
/// shows and `bottledCardUpgradeCheck` are display; the metrics are metrics).
fn upgrade_cards(g: &mut Game) {
    let mut upgradable = card_group::master_deck_upgradable(g);
    let seed = rng!(g, MiscRng.random_long(), site!("ShiningLight#upgradeCards"));
    java_shuffle(&mut upgradable, &mut JavaUtilRandom::new(seed));
    if !upgradable.is_empty() {
        let n = if upgradable.len() == 1 { 1 } else { 2 };
        for &i in upgradable.iter().take(n) {
            abstract_card::upgrade_in(g, abstract_card::CardAt::Master(i));
        }
    }
}
