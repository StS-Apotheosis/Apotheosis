//! Java: com/megacrit/cardcrawl/events/exordium/GoldenWing.java — pray (7 damage, then a card
//! removal through a purge grid polled in `update()`), destroy the statue for 50-80 gold on
//! `miscRng` when the deck has an attack of 10+ base damage, or leave.

use crate::cards::card_group;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::EventId;
use crate::screens::grid_select_screen;
use crate::{rng, site};

/// `GoldenWing`.
pub struct GoldenWing;

/// The generated id the class registers under (`EventId::GoldenWing`).
pub const ID: EventId = EventId::GoldenWing;

crate::java_enum! {
    /// `GoldenWing.CUR_SCREEN` (:134-138).
    pub enum CurScreen { Intro = "INTRO", Purge = "PURGE", Map = "MAP" }
}

crate::java_fields! {
    /// The instance fields (:25, :30-31, :35-36) in javap order (the gold and damage bounds are
    /// static).
    pub struct Fields {
        damage: i32 = "damage",
        can_attack: bool = "canAttack",
        purge_result: bool = "purgeResult",
        gold_amount: i32 = "goldAmount",
        screen: CurScreen = "screen",
    }
}

/// `CardHelper.hasCardWithXDamage(damage)` (J:helpers/CardHelper.java:52-61): an ATTACK in the
/// master deck with `baseDamage >= 10` (the literal, not the argument).
fn has_card_with_x_damage(g: &Game) -> bool {
    g.player
        .master_deck
        .iter()
        .any(|c| c.card_type() == CardType::Attack && c.base_damage >= 10)
}

impl EventClass for GoldenWing {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::GoldenWing(Fields {
            damage: 7,
            can_attack: false,
            purge_result: false,
            gold_amount: 0,
            screen: CurScreen::Intro,
        })
    }

    /// `GoldenWing()` (:38-49): `canAttack`, then the buttons ([`intro_page`]).
    fn construct(g: &mut Game) {
        let can_attack = has_card_with_x_damage(g);
        Self::f_mut(g).can_attack = can_attack;
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]: the fields `damage` and `canAttack`).
    /// The pages after it and the screens over them are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen != CurScreen::Intro {
            return Err("a page not rebuilt here");
        }
        intro_page(g);
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the PURGE page, and the MAP page
    /// with its purge grid.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        let f = Self::f(g);
        Ok(match f.screen {
            CurScreen::Purge => Some((8, Picker::Closed)),
            CurScreen::Map if f.purge_result => Some((7, Picker::Purge)),
            CurScreen::Map => Some((7, Picker::Closed)),
            _ => None,
        })
    }

    /// `update()` (:52-58) after `super.update()`: `purgeLogic()` (:113-122); the
    /// `this.waitForInput` check reads a base field nothing sets (dead code).
    fn update(g: &mut Game) {
        if Self::f(g).purge_result && !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty() {
            let c = crate::events::deck_selected_uid(g, 0);
            card_group::master_deck_remove_card(g, c);
            g.ui.grid.deck_selected.clear();
            Self::f_mut(g).purge_result = false;
        }
    }

    /// `buttonEffect(buttonPressed)` (:61-111).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => match button_pressed {
                0 => {
                    // `new DamageInfo(player, damage)`: NORMAL damage the player deals herself.
                    let d = Self::f(g).damage;
                    let mut info = DamageInfo::normal(Some(Creature::Player), d);
                    abstract_player::damage(g, &mut info);
                    // FlashAtkImgEffect: cosmetic
                    Self::f_mut(g).screen = CurScreen::Purge;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 8, &[], false);
                    e.dialog.remove_option(1);
                    e.dialog.remove_option(1);
                }
                1 => {
                    if Self::f(g).can_attack {
                        let gold = rng!(
                            g,
                            MiscRng.random_range(50, 80),
                            site!("GoldenWing#buttonEffect")
                        );
                        Self::f_mut(g).gold_amount = gold;
                        // RainingGoldEffect: cosmetic
                        abstract_player::gain_gold(g, gold);
                        Self::f_mut(g).screen = CurScreen::Map;
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 7, &[], false);
                        e.dialog.remove_option(1);
                        e.dialog.remove_option(1);
                    }
                }
                _ => {
                    Self::f_mut(g).screen = CurScreen::Map;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 7, &[], false);
                    e.dialog.remove_option(1);
                    e.dialog.remove_option(1);
                }
            },
            CurScreen::Purge => {
                let cards = events::purgeable_without_bottled(g);
                grid_select_screen::open_master_deck(g, cards, 1, false, false, false, true);
                ev_mut(g).dialog.update_option(0, 7, &[], false);
                let f = Self::f_mut(g);
                f.purge_result = true;
                f.screen = CurScreen::Map;
            }
            CurScreen::Map => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`GoldenWing()`, :41-48), from the fields `damage` and `canAttack`:
/// pray (OPTIONS 0 with the damage), destroy (2 with 50 and 80) or its disabled form (5 with 10)
/// without an attack of 10 damage, leave (7). [`GoldenWing::construct`]'s and
/// [`GoldenWing::relabel`]'s.
fn intro_page(g: &mut Game) {
    let Fields {
        damage, can_attack, ..
    } = *GoldenWing::f(g);
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[damage], false);
    if can_attack {
        d.add_option(2, &[50, 80], false);
    } else {
        d.add_option(5, &[10], !can_attack);
    }
    d.add_option(7, &[], false);
}
