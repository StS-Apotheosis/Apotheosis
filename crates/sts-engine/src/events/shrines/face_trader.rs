//! Java: com/megacrit/cardcrawl/events/shrines/FaceTrader.java — touch for 75 gold (50 at A15+)
//! and `maxHealth / 10` damage (at least 1), trade for a random face relic (`miscRng`), or leave.

use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{EventId, RelicId};
use crate::relics::Relic;
use crate::rng::{JavaUtilRandom, java_shuffle};
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `FaceTrader`.
pub struct FaceTrader;

/// The generated id the class registers under (`EventId::FaceTrader`).
pub const ID: EventId = EventId::FaceTrader;

crate::java_enum! {
    /// `FaceTrader.CurScreen` (:128-132).
    pub enum CurScreen { Intro = "INTRO", Main = "MAIN", Result = "RESULT" }
}

crate::java_fields! {
    /// The instance field (:25). `goldReward` and `damage` (:23-24) are Java statics the
    /// constructor rewrites: kept here as the port's own fields.
    pub struct Fields {
        screen: CurScreen = "screen",
        gold_reward: i32 = "goldReward" [rust_only],
        damage: i32 = "damage" [rust_only],
    }
}

impl EventClass for FaceTrader {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::FaceTrader(Fields {
            screen: CurScreen::Intro,
            gold_reward: 0,
            damage: 0,
        })
    }

    /// `FaceTrader()` (:27-41): the statics ([`set_statics`]), then the first page
    /// ([`intro_page`]).
    fn construct(g: &mut Game) {
        set_statics(g);
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own code: the statics the state cannot hold (Java statics, the
    /// port's `[rust_only]` fields, [`set_statics`]) and the button ([`intro_page`]). The `damage`
    /// is the max HP's at the build (`maxHealth / 10`, read by the MAIN page's label and the
    /// touch), which a Fruit Juice drunk on the page moves: rebuilt from the max HP now
    /// ([`Relabelled::LiveValue`]). The MAIN page likewise; the RESULT page has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        set_statics(g);
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Main => {
                let (damage, gold) = (Self::f(g).damage, Self::f(g).gold_reward);
                let dialog = &mut ev_mut(g).dialog;
                dialog.add_option(0, &[damage, gold], false);
                dialog.add_option(2, &[], false);
                dialog.add_option(3, &[], false);
            }
            CurScreen::Result => {
                ev_mut(g).dialog.add_option(3, &[], false);
                return Ok(Relabelled::Exact);
            }
        }
        Ok(Relabelled::LiveValue)
    }

    /// `buttonEffect(buttonPressed)` (:44-86).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                if button_pressed == 0 {
                    let (damage, gold) = (Self::f(g).damage, Self::f(g).gold_reward);
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 0, &[damage, gold], false);
                    e.dialog.add_option(2, &[], false);
                    e.dialog.add_option(3, &[], false);
                    Self::f_mut(g).screen = CurScreen::Main;
                }
            }
            CurScreen::Main => {
                match button_pressed {
                    0 => {
                        // RainingGoldEffect: cosmetic
                        let (damage, gold) = (Self::f(g).damage, Self::f(g).gold_reward);
                        abstract_player::gain_gold(g, gold);
                        let mut info = DamageInfo::normal(None, damage);
                        abstract_player::damage(g, &mut info);
                        // ATTACK_POISON: cosmetic
                    }
                    1 => {
                        let r = random_face(g);
                        abstract_room::spawn_relic_and_obtain(g, r);
                    }
                    _ => {}
                }
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(3, &[], false);
                Self::f_mut(g).screen = CurScreen::Result;
            }
            CurScreen::Result => events::open_map(g),
        }
    }
}

/// The constructor's statics (:29-38): `goldReward` by ascension (50 at A15+, else 75),
/// `damage = maxHealth / 10` (Java int division) floored at 1. [`FaceTrader::construct`]'s and
/// [`FaceTrader::relabel`]'s.
fn set_statics(g: &mut Game) {
    let gold = if g.ascension_level >= 15 { 50 } else { 75 };
    let mut damage = g.player.c.max_hp.wrapping_div(10);
    if damage == 0 {
        damage = 1;
    }
    let f = FaceTrader::f_mut(g);
    f.gold_reward = gold;
    f.damage = damage;
}

/// The constructor's button (:40): OPTIONS 4. [`FaceTrader::construct`]'s and
/// [`FaceTrader::relabel`]'s.
fn intro_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(4, &[], false);
}

/// `getRandomFace()` (:88-116): the five faces not held (a Circlet when all are), shuffled with
/// `new Random(miscRng.randomLong())`; the first.
fn random_face(g: &mut Game) -> Relic {
    let mut ids: Vec<RelicId> = [
        RelicId::CultistMask,
        RelicId::FaceOfCleric,
        RelicId::GremlinMask,
        RelicId::NlothsMask,
        RelicId::SsserpentHead,
    ]
    .into_iter()
    .filter(|&id| !abstract_player::has_relic(g, id))
    .collect();
    if ids.is_empty() {
        ids.push(RelicId::Circlet);
    }
    let seed = rng!(g, MiscRng.random_long(), site!("FaceTrader#getRandomFace"));
    java_shuffle(&mut ids, &mut JavaUtilRandom::new(seed));
    Relic::make_copy(ids[0])
}
