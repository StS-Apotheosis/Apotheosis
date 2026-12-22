//! Java: com/megacrit/cardcrawl/events/exordium/GoopPuddle.java (`World of Goop`) — 75 gold
//! for 11 damage, or leave some gold behind (20-50 on `miscRng`, 35-75 at A15+, capped at the
//! purse).

use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::EventId;
use crate::{rng, site};

/// `GoopPuddle` (`World of Goop`).
pub struct GoopPuddle;

/// The generated id the class registers under (`EventId::WorldOfGoop`).
pub const ID: EventId = EventId::WorldOfGoop;

crate::java_enum! {
    /// `GoopPuddle.CurScreen` (:93-96).
    pub enum CurScreen { Intro = "INTRO", Result = "RESULT" }
}

crate::java_fields! {
    /// The instance fields (:23-26) in javap order.
    pub struct Fields {
        screen: CurScreen = "screen",
        damage: i32 = "damage",
        gold: i32 = "gold",
        gold_loss: i32 = "goldLoss",
    }
}

impl EventClass for GoopPuddle {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::WorldOfGoop(Fields {
            screen: CurScreen::Intro,
            damage: 11,
            gold: 75,
            gold_loss: 0,
        })
    }

    /// `GoopPuddle()` (:28-42): the loss on `miscRng` by ascension, capped at the player's gold;
    /// two buttons ([`intro_page`]).
    fn construct(g: &mut Game) {
        let mut gold_loss = if g.ascension_level >= 15 {
            rng!(g, MiscRng.random_range(35, 75), site!("GoopPuddle#<init>"))
        } else {
            rng!(g, MiscRng.random_range(20, 50), site!("GoopPuddle#<init>"))
        };
        if gold_loss > g.player.c.gold {
            gold_loss = g.player.c.gold;
        }
        Self::f_mut(g).gold_loss = gold_loss;
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]: the fields `gold`, `damage` and
    /// `goldLoss`, the loss as rolled and capped at the build). The RESULT page has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Result => ev_mut(g).dialog.add_option(5, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:45-49): a sound.

    /// `buttonEffect(buttonPressed)` (:52-82).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => match button_pressed {
                0 => {
                    ev_mut(g).dialog.clear_all_dialogs();
                    let d = Self::f(g).damage;
                    let mut info = DamageInfo::normal(Some(Creature::Player), d);
                    abstract_player::damage(g, &mut info);
                    // FlashAtkImgEffect, RainingGoldEffect: cosmetic
                    let gold = Self::f(g).gold;
                    abstract_player::gain_gold(g, gold);
                    ev_mut(g).dialog.add_option(5, &[], false);
                    Self::f_mut(g).screen = CurScreen::Result;
                }
                1 => {
                    let loss = Self::f(g).gold_loss;
                    abstract_player::lose_gold(g, loss);
                    let e = ev_mut(g);
                    e.dialog.clear_all_dialogs();
                    e.dialog.add_option(5, &[], false);
                    Self::f_mut(g).screen = CurScreen::Result;
                }
                _ => {}
            },
            CurScreen::Result => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`GoopPuddle()`, :40-41), from the fields `gold`, `damage` and
/// `goldLoss`: OPTIONS 0 with the gold and the damage, 3 with the loss.
/// [`GoopPuddle::construct`]'s and [`GoopPuddle::relabel`]'s.
fn intro_page(g: &mut Game) {
    let Fields {
        damage,
        gold,
        gold_loss,
        ..
    } = *GoopPuddle::f(g);
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[gold, damage], false);
    d.add_option(3, &[gold_loss], false);
}
