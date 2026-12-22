//! Java: com/megacrit/cardcrawl/events/beyond/MindBloom.java — fight an Act-1 boss (picked on
//! `miscRng` at the click) for 50 gold (25 at A13+), a rare relic and a card reward; upgrade every
//! card for Mark of the Bloom; or, up to floor 40 of the act's 50, 999 gold and two Normality,
//! past it a full heal and a Doubt.
//!
//! Nothing is pre-rolled: the boss is drawn at the fight button (`miscRng.randomLong()`), the rare
//! relic at the same click (the pool's front). The fight's exit is the reward screen's Proceed to
//! the map (`ui::proceed_button`, the combat events' exits).

use crate::cards::abstract_card;
use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::RelicTier;
use crate::generated::ids::{CardId, EncounterId, EventId, RelicId};
use crate::helpers::monster_helper;
use crate::relics::Relic;
use crate::rng::{JavaUtilRandom, java_shuffle};
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `MindBloom`.
pub struct MindBloom;

/// The generated id the class registers under (`EventId::MindBloom`).
pub const ID: EventId = EventId::MindBloom;

crate::java_enum! {
    /// `MindBloom.CurScreen` (:145-149).
    pub enum CurScreen { Intro = "INTRO", Fight = "FIGHT", Leave = "LEAVE" }
}

crate::java_fields! {
    /// J:events/beyond/MindBloom.java:34 (the texts are static).
    pub struct Fields {
        screen: CurScreen = "screen",
    }
}

impl EventClass for MindBloom {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::MindBloom(Fields {
            screen: CurScreen::Intro,
        })
    }

    /// `MindBloom()` (:36-45): fight (OPTIONS 0), upgrade (3), and with `floorNum % 50 <= 40` the
    /// gold (1, with the Normality preview), else the heal (2, with the Doubt preview).
    fn construct(g: &mut Game) {
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]: the floor, which no input of the page
    /// can change). The LEAVE page's one button; the FIGHT page (a fight under way) is refused.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Leave => ev_mut(g).dialog.add_option(4, &[], false),
            CurScreen::Fight => return Err("fight in progress"),
        }
        Ok(Relabelled::Exact)
    }

    /// `buttonEffect(buttonPressed)` (:48-134). The body texts, the music, the effects' positions
    /// (`MathUtils.random`, unseeded), the ShowCardBrieflyEffects, the UpgradeShineEffects, the
    /// RainingGoldEffect, `bottledCardUpgradeCheck` (a relic's description) and the metrics are
    /// display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                match button_pressed {
                    0 => {
                        Self::f_mut(g).screen = CurScreen::Fight;
                        // :57-62 the three Act-1 bosses shuffled with `new
                        // Random(miscRng.randomLong())`, the first fought.
                        let mut list = [
                            EncounterId::TheGuardian,
                            EncounterId::Hexaghost,
                            EncounterId::SlimeBoss,
                        ];
                        let seed = rng!(g, MiscRng.random_long(), site!("MindBloom#buttonEffect"));
                        java_shuffle(&mut list, &mut JavaUtilRandom::new(seed));
                        monster_helper::get_encounter(g, list[0]);
                        g.room.rewards.clear();
                        let gold = if g.ascension_level >= 13 { 25 } else { 50 };
                        abstract_room::add_gold_to_rewards(g, gold);
                        abstract_room::add_relic_to_rewards(g, RelicTier::Rare);
                        events::enter_combat_from_image(g);
                        // `lastCombatMetricKey = "Mind Bloom Boss Battle"`: no encounter key. Its
                        // readers (Shield and Spear's checks, the canonical dump's MathUtils
                        // placement) see it as any other key, as `None` reads.
                        g.last_combat_metric_key = None;
                    }
                    1 => {
                        Self::f_mut(g).screen = CurScreen::Leave;
                        // :81-94 every upgradable master-deck card upgraded, in deck order.
                        for i in 0..g.player.master_deck.len() {
                            if abstract_card::can_upgrade(&g.player.master_deck[i]) {
                                abstract_card::upgrade_in(g, abstract_card::CardAt::Master(i));
                            }
                        }
                        let r = Relic::make_copy(RelicId::MarkOfTheBloom);
                        abstract_room::spawn_relic_and_obtain(g, r);
                        ev_mut(g).dialog.update_option(0, 4, &[], false);
                    }
                    2 => {
                        Self::f_mut(g).screen = CurScreen::Leave;
                        if g.floor_num % 50 <= 40 {
                            abstract_player::gain_gold(g, 999);
                            for _ in 0..2 {
                                let c = events::new_card(g, CardId::Normality);
                                events::obtain_in_effect_list(g, c);
                            }
                        } else {
                            let curse = events::new_card(g, CardId::Doubt);
                            let max = g.player.c.max_hp;
                            abstract_player::heal(g, max);
                            events::obtain_in_effect_list(g, curse);
                        }
                        ev_mut(g).dialog.update_option(0, 4, &[], false);
                    }
                    _ => {}
                }
                ev_mut(g).dialog.clear_remaining_options();
            }
            CurScreen::Leave | CurScreen::Fight => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`MindBloom()`, :38-44), from the floor: fight (OPTIONS 0),
/// upgrade (3), and with `floorNum % 50 <= 40` the gold (1), else the heal (2).
/// [`MindBloom::construct`]'s and [`MindBloom::relabel`]'s.
fn intro_page(g: &mut Game) {
    let early = g.floor_num % 50 <= 40;
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[], false);
    d.add_option(3, &[], false);
    if early {
        d.add_option(1, &[], false);
    } else {
        d.add_option(2, &[], false);
    }
}
