//! Java: com/megacrit/cardcrawl/events/city/CursedTome.java — read the tome page by page (1, 2,
//! then 3 HP lost), then take a random book relic the player lacks (Necronomicon, Enchiridion,
//! Nilry's Codex; a Circlet when all are held) for 10 HP (15 at A15+) through the reward screen,
//! or stop for 3 HP; or leave at once.

use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::{DamageType, RoomPhase};
use crate::generated::ids::{EventId, RelicId};
use crate::relics::Relic;
use crate::rooms::abstract_room;
use crate::screens::combat_reward_screen;
use crate::{rng, site};

/// `CursedTome` (`Cursed Tome`).
pub struct CursedTome;

/// The generated id the class registers under (`EventId::CursedTome`).
pub const ID: EventId = EventId::CursedTome;

/// The option labels (the static `OPT_*` strings, :168-173): their OPTIONS indices.
const OPT_READ: i32 = 0;
const OPT_CONTINUE_1: i32 = 1;
const OPT_CONTINUE_2: i32 = 2;
const OPT_CONTINUE_3: i32 = 3;
const OPT_STOP: i32 = 4;
/// `OPTIONS[5] + finalDmg + OPTIONS[6]`, the take button.
const OPT_TAKE: i32 = 5;
const OPT_LEAVE: i32 = 7;

crate::java_enum! {
    /// `CursedTome.CurScreen` (:176-183).
    pub enum CurScreen { Intro = "INTRO", Page1 = "PAGE_1", Page2 = "PAGE_2", Page3 = "PAGE_3", LastPage = "LAST_PAGE", End = "END" }
}

crate::java_fields! {
    /// J:events/city/CursedTome.java:39-41 (the damages are static).
    pub struct Fields {
        final_dmg: i32 = "finalDmg",
        damage_taken: i32 = "damageTaken",
        screen: CurScreen = "screen",
    }
}

impl EventClass for CursedTome {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::CursedTome(Fields {
            final_dmg: 0,
            damage_taken: 0,
            screen: CurScreen::Intro,
        })
    }

    /// `CursedTome()` (:43-55): `noCardsInRewards = true`, `damageTaken = 0`, `finalDmg` 15 at
    /// A15+ else 10, read (OPT_READ), leave (OPT_LEAVE).
    fn construct(g: &mut Game) {
        let final_dmg = if g.ascension_level >= 15 { 15 } else { 10 };
        let f = Self::f_mut(g);
        f.damage_taken = 0;
        f.final_dmg = final_dmg;
        ev_mut(g).no_cards_in_rewards = true;
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]). Each reading page has one button,
    /// the last two (the damage is the field `finalDmg`), the END page one.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Page1 => ev_mut(g).dialog.add_option(OPT_CONTINUE_1, &[], false),
            CurScreen::Page2 => ev_mut(g).dialog.add_option(OPT_CONTINUE_2, &[], false),
            CurScreen::Page3 => ev_mut(g).dialog.add_option(OPT_CONTINUE_3, &[], false),
            CurScreen::LastPage => {
                let cost = Self::f(g).final_dmg;
                let dialog = &mut ev_mut(g).dialog;
                dialog.add_option(OPT_TAKE, &[cost], false);
                dialog.add_option(OPT_STOP, &[], false);
            }
            CurScreen::End => ev_mut(g).dialog.add_option(OPT_LEAVE, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the END page under the book's
    /// reward screen.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        let rewards = g.ui.screen == crate::generated::enums::CurrentScreen::CombatReward;
        let end = Self::f(g).screen == CurScreen::End;
        Ok((end && rewards).then_some((OPT_LEAVE, Picker::Reward)))
    }

    /// `buttonEffect(buttonPressed)` (:58-127). The sounds and body texts are display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                if button_pressed == 0 {
                    e.dialog.clear_all_dialogs();
                    e.dialog.add_option(OPT_CONTINUE_1, &[], false);
                    Self::f_mut(g).screen = CurScreen::Page1;
                } else {
                    e.dialog.clear_all_dialogs();
                    e.dialog.add_option(OPT_LEAVE, &[], false);
                    Self::f_mut(g).screen = CurScreen::End;
                    // logMetricIgnored: metrics
                }
            }
            CurScreen::Page1 => {
                hp_loss(g, 1);
                let f = Self::f_mut(g);
                f.damage_taken = f.damage_taken.wrapping_add(1);
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(OPT_CONTINUE_2, &[], false);
                Self::f_mut(g).screen = CurScreen::Page2;
            }
            CurScreen::Page2 => {
                hp_loss(g, 2);
                let f = Self::f_mut(g);
                f.damage_taken = f.damage_taken.wrapping_add(2);
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(OPT_CONTINUE_3, &[], false);
                Self::f_mut(g).screen = CurScreen::Page3;
            }
            CurScreen::Page3 => {
                hp_loss(g, 3);
                let f = Self::f_mut(g);
                f.damage_taken = f.damage_taken.wrapping_add(3);
                let final_dmg = f.final_dmg;
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(OPT_TAKE, &[final_dmg], false);
                e.dialog.add_option(OPT_STOP, &[], false);
                Self::f_mut(g).screen = CurScreen::LastPage;
            }
            CurScreen::LastPage => {
                if button_pressed == 0 {
                    let final_dmg = Self::f(g).final_dmg;
                    hp_loss(g, final_dmg);
                    let f = Self::f_mut(g);
                    f.damage_taken = f.damage_taken.wrapping_add(final_dmg);
                    random_book(g);
                    let e = ev_mut(g);
                    e.dialog.clear_all_dialogs();
                    e.dialog.add_option(OPT_LEAVE, &[], false);
                } else {
                    hp_loss(g, 3);
                    let f = Self::f_mut(g);
                    f.damage_taken = f.damage_taken.wrapping_add(3);
                    // logMetricTakeDamage: metrics
                    let e = ev_mut(g);
                    e.dialog.clear_all_dialogs();
                    e.dialog.add_option(OPT_LEAVE, &[], false);
                    Self::f_mut(g).screen = CurScreen::End;
                }
            }
            CurScreen::End => {
                let e = ev_mut(g);
                e.dialog.update_option(0, OPT_LEAVE, &[], false);
                e.dialog.clear_remaining_options();
                events::open_map(g);
            }
        }
    }
}

/// `player.damage(new DamageInfo(null, amount, DamageType.HP_LOSS))`.
fn hp_loss(g: &mut Game, amount: i32) {
    let mut info = DamageInfo::new(None, amount, DamageType::HpLoss);
    abstract_player::damage(g, &mut info);
}

/// `randomBook()` (:129-154): the books the player lacks, in the order Necronomicon,
/// Enchiridion, Nilry's Codex (a Circlet when all are held), one picked on
/// `miscRng.random(size − 1)`; the room's rewards become that relic, the room COMPLETE, the
/// reward screen opens (no card reward: `noCardsInRewards`), `screen = END`. The candidates are
/// `makeCopy()` objects; only the picked one is kept.
fn random_book(g: &mut Game) {
    let mut possible: [RelicId; 3] = [RelicId::Circlet; 3];
    let mut n = 0;
    for id in [
        RelicId::Necronomicon,
        RelicId::Enchiridion,
        RelicId::NilrysCodex,
    ] {
        if !abstract_player::has_relic(g, id) {
            possible[n] = id;
            n += 1;
        }
    }
    if n == 0 {
        possible[0] = RelicId::Circlet;
        n = 1;
    }
    let k = rng!(
        g,
        MiscRng.random(n as i32 - 1),
        site!("CursedTome#randomBook")
    );
    let r = Relic::make_copy(possible[k as usize]);
    // logMetricTakeDamage: metrics
    g.room.rewards.clear();
    abstract_room::add_relic_object_to_rewards(g, r);
    g.room.phase = RoomPhase::Complete;
    combat_reward_screen::open(g);
    CursedTome::f_mut(g).screen = CurScreen::End;
}

/// The constructor's buttons (`CursedTome()`, :53-54): read (OPT_READ), leave (OPT_LEAVE).
/// [`CursedTome::construct`]'s and [`CursedTome::relabel`]'s.
fn intro_page(g: &mut Game) {
    let d = &mut ev_mut(g).dialog;
    d.add_option(OPT_READ, &[], false);
    d.add_option(OPT_LEAVE, &[], false);
}
