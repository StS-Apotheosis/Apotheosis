//! Java: com/megacrit/cardcrawl/events/exordium/DeadAdventurer.java — a room event: search the
//! body up to three times (gold, nothing, a relic, in a `miscRng`-shuffled order) with a rising
//! chance (25%, 35% at A15+, +25 per search) of an elite fight (3 Sentries, Gremlin Nob or
//! Lagavulin, rolled on `miscRng` at construction) in the event room, whose rewards are the
//! unsearched gold and relic; or leave. A combat event: `enterCombat()` starts the fight here and
//! the room completes after it (track C's end-battle block).

use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::{EncounterId, EventId, RelicId};
use crate::helpers::monster_helper;
use crate::rng::{JavaUtilRandom, java_shuffle};
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `DeadAdventurer`.
pub struct DeadAdventurer;

/// The generated id the class registers under (`EventId::DeadAdventurer`).
pub const ID: EventId = EventId::DeadAdventurer;

crate::java_enum! {
    /// `DeadAdventurer.CUR_SCREEN` (:236-241).
    pub enum CurScreen { Intro = "INTRO", Fail = "FAIL", Success = "SUCCESS", Escape = "ESCAPE" }
}

crate::java_fields! {
    /// The instance fields (:36-47) in javap order. `x`, `y` (the spawn position of the gold and
    /// relic effects, `800 * xScale`, `floorY`) and `adventurerImg` are display: the oracle gate's
    /// `UNDECLARED_ALLOWED`. `enemy` is public (DESIGN §7.4: the text names the foe); the
    /// shuffled `rewards` order is private.
    pub struct Fields {
        num_rewards: i32 = "numRewards",
        encounter_chance: i32 = "encounterChance",
        rewards: Vec<&'static str> = "rewards",
        enemy: i32 = "enemy",
        screen: CurScreen = "screen",
        gold_reward_metric: i32 = "goldRewardMetric",
        relic_reward_metric: Option<RelicId> = "relicRewardMetric",
    }
}

impl EventClass for DeadAdventurer {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Room;
    const HIDDEN_PREROLL: bool = true;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::DeadAdventurer(Fields {
            num_rewards: 0,
            encounter_chance: 0,
            rewards: Vec::with_capacity(3),
            enemy: 0,
            screen: CurScreen::Intro,
            gold_reward_metric: 0,
            relic_reward_metric: None,
        })
    }

    /// `DeadAdventurer()` (:49-79): the rewards shuffled with `new Random(miscRng.randomLong())`,
    /// the chance by ascension, `enemy = miscRng.random(0, 2)`, the body (text), two buttons
    /// ([`intro_page`]), `hasDialog`, `hasFocus`.
    fn construct(g: &mut Game) {
        let mut rewards = vec!["GOLD", "NOTHING", "RELIC"];
        let seed = rng!(g, MiscRng.random_long(), site!("DeadAdventurer#<init>"));
        java_shuffle(&mut rewards, &mut JavaUtilRandom::new(seed));
        let chance = if g.ascension_level >= 15 { 35 } else { 25 };
        let enemy = rng!(
            g,
            MiscRng.random_range(0, 2),
            site!("DeadAdventurer#<init>")
        );
        let f = Self::f_mut(g);
        f.rewards = rewards;
        f.encounter_chance = chance;
        f.enemy = enemy;
        intro_page(g);
        let e = ev_mut(g);
        e.has_dialog = true;
        e.has_focus = true;
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO with no
    /// search made), through the constructor's own builder ([`intro_page`]: the field
    /// `encounterChance`). INTRO after a search (`randomReward()`, :195-198, `numRewards` > 0) has
    /// its own label with the raised chance; FAIL, SUCCESS and ESCAPE one button each.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro if Self::f(g).num_rewards == 0 => intro_page(g),
            CurScreen::Intro => {
                let chance = Self::f(g).encounter_chance;
                let dialog = &mut ev_mut(g).dialog;
                dialog.add_option(3, &[chance], false);
                dialog.add_option(1, &[], false);
            }
            CurScreen::Fail => ev_mut(g).dialog.add_option(2, &[], false),
            CurScreen::Success | CurScreen::Escape => ev_mut(g).dialog.add_option(1, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    /// The determinizer's re-roll (`crate::determinize`): the constructor's shuffle (:50-53) run
    /// again over the entries not searched yet, on the determinized `miscRng`: the order of what
    /// remains is hidden (each search reveals its head), the set is not (each result was shown).
    /// The entries are first put in a canonical order (sorted), so the result is a function of
    /// the remaining set and the seed, never of the hidden order it replaces. At FAIL the order
    /// still decides the reward items' order; at SUCCESS and ESCAPE the list is empty or dead.
    /// At the FAIL page, before the fight, the elite the search woke (built at :112) is built
    /// again on the determinized `monsterHpRng` (its HP rolls are hidden until the fight); the
    /// gold the page pre-added (:109, `RewardItem::hidden`) is re-rolled by the determinizer.
    fn determinize(g: &mut Game) {
        let seed = rng!(g, MiscRng.random_long(), site!("DeadAdventurer#<init>"));
        let mut r = JavaUtilRandom::new(seed);
        let rewards = &mut Self::f_mut(g).rewards;
        rewards.sort_unstable();
        java_shuffle(rewards, &mut r);
        if Self::f(g).screen == CurScreen::Fail && g.room.phase == RoomPhase::Event {
            events::rebuild_hidden_encounter(g, monster(Self::f(g).enemy));
        }
    }

    /// The RL env's rows (DESIGN §7.4): the dialog's buttons, and on the buttons that lead to the
    /// fight (Search and Continue, OPTIONS 0 and 3 with the chance; Fight, OPTIONS 2) the elite
    /// the intro's text names by its wounds (`enemy`: DESCRIPTIONS 3, 4 or 5, :60-74; public
    /// from the first page on, as the player read it, though the later pages' text replaces it).
    fn options(g: &Game, out: &mut Vec<events::OptionRow>) {
        events::dialog_options(g, out);
        let enemy = monster(Self::f(g).enemy);
        for o in out.iter_mut() {
            if matches!(o.label, 0 | 2 | 3) {
                o.names = Some(events::Named::Encounter(enemy));
            }
        }
    }

    // `update()` (:82-93): the image colour (display) and a second `buttonEffect` check, a no-op
    // after `super.update()` consumed the press.

    /// `buttonEffect(buttonPressed)` (:96-152).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => match button_pressed {
                0 => {
                    let roll = rng!(
                        g,
                        MiscRng.random_range(0, 99),
                        site!("DeadAdventurer#buttonEffect")
                    );
                    if roll < Self::f(g).encounter_chance {
                        Self::f_mut(g).screen = CurScreen::Fail;
                        let e = ev_mut(g);
                        e.dialog.update_option(0, 2, &[], false);
                        e.dialog.remove_option(1);
                        // not a daily run
                        let gold = rng!(
                            g,
                            MiscRng.random_range(25, 35),
                            site!("DeadAdventurer#buttonEffect")
                        );
                        abstract_room::add_gold_to_rewards(g, gold);
                        // Not Java: the rolled gold is hidden until the reward screen.
                        abstract_room::note_hidden_gold(g, gold, 25, 35);
                        let key = monster(Self::f(g).enemy);
                        monster_helper::get_encounter(g, key);
                        g.room.elite_trigger = true;
                    } else {
                        random_reward(g);
                    }
                }
                1 => {
                    Self::f_mut(g).screen = CurScreen::Escape;
                    let e = ev_mut(g);
                    e.dialog.update_option(0, 1, &[], false);
                    e.dialog.remove_option(1);
                }
                _ => {}
            },
            CurScreen::Success => events::open_map(g),
            CurScreen::Fail => {
                let rewards = Self::f(g).rewards.clone();
                for s in rewards {
                    if s == "GOLD" {
                        abstract_room::add_gold_to_rewards(g, 30);
                    } else if s == "RELIC" {
                        let tier = abstract_dungeon::return_random_relic_tier(g);
                        abstract_room::add_relic_to_rewards(g, tier);
                        // Not Java: the tier was rolled, hidden as the relic is.
                        abstract_room::note_hidden_relic_tier(g);
                    }
                }
                events::enter_combat(g);
                g.last_combat_metric_key = Some(monster(Self::f(g).enemy));
                let f = Self::f_mut(g);
                f.num_rewards = f.num_rewards.wrapping_add(1);
                // logMetric: metrics
            }
            CurScreen::Escape => events::open_map(g),
        }
    }
}

/// The constructor's buttons (`DeadAdventurer()`, :75-76), from the field `encounterChance`:
/// OPTIONS 0 with the chance (search), 1 (leave). [`DeadAdventurer::construct`]'s and
/// [`DeadAdventurer::relabel`]'s.
fn intro_page(g: &mut Game) {
    let chance = DeadAdventurer::f(g).encounter_chance;
    let d = &mut ev_mut(g).dialog;
    d.add_option(0, &[chance], false);
    d.add_option(1, &[], false);
}

/// `getMonster()` (:154-163).
fn monster(enemy: i32) -> EncounterId {
    match enemy {
        0 => EncounterId::Sentries3,
        1 => EncounterId::GremlinNob,
        _ => EncounterId::LagavulinEvent,
    }
}

/// `randomReward()` (:165-200): the next shuffled reward (gold 30; nothing; a random screenless
/// relic spawned), then the third search ends the event, else the search button shows the new
/// chance.
fn random_reward(g: &mut Game) {
    let f = DeadAdventurer::f_mut(g);
    f.num_rewards = f.num_rewards.wrapping_add(1);
    f.encounter_chance = f.encounter_chance.wrapping_add(25);
    let next = f.rewards.remove(0);
    match next {
        "GOLD" => {
            // EffectHelper.gainGold: cosmetic
            abstract_player::gain_gold(g, 30);
            DeadAdventurer::f_mut(g).gold_reward_metric = 30;
        }
        "NOTHING" => {}
        "RELIC" => {
            let tier = abstract_dungeon::return_random_relic_tier(g);
            let r = abstract_dungeon::return_random_screenless_relic(g, tier);
            DeadAdventurer::f_mut(g).relic_reward_metric = Some(r.id);
            abstract_room::spawn_relic_and_obtain(g, r);
        }
        _ => {}
    }
    let (n, chance) = {
        let f = DeadAdventurer::f(g);
        (f.num_rewards, f.encounter_chance)
    };
    if n == 3 {
        let e = ev_mut(g);
        e.dialog.update_option(0, 1, &[], false);
        e.dialog.remove_option(1);
        DeadAdventurer::f_mut(g).screen = CurScreen::Success;
    } else {
        let e = ev_mut(g);
        e.dialog.update_option(0, 3, &[chance], false);
        e.dialog.update_option(1, 1, &[], false);
        DeadAdventurer::f_mut(g).screen = CurScreen::Intro;
    }
}
