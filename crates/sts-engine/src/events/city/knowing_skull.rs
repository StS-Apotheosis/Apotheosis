//! Java: com/megacrit/cardcrawl/events/city/KnowingSkull.java — a one-time event of TheCity
//! (`getShrine`: more than 12 HP): ask for a potion, 90 gold or an uncommon colorless card, each
//! for its HP cost (6 at first, +1 per ask of that kind), as often as the HP lasts, then leave
//! for 6 HP.

use crate::cards::abstract_card;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::{CardRarity, DamageType};
use crate::generated::ids::{EventId, RelicId};
use crate::helpers::potion_helper;

/// `KnowingSkull` (`Knowing Skull`).
pub struct KnowingSkull;

/// The generated id the class registers under (`EventId::KnowingSkull`).
pub const ID: EventId = EventId::KnowingSkull;

/// `GOLD_REWARD` (:37).
pub const GOLD_REWARD: i32 = 90;

crate::java_enum! {
    /// `KnowingSkull.CurScreen` (:175-179).
    pub enum CurScreen { Intro1 = "INTRO_1", Ask = "ASK", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// J:events/city/KnowingSkull.java:33-43: the costs, the screen, the metrics' running totals
    /// and the potions' and cards' ids (declared state). `optionsChosen` (the metrics string) and
    /// `options` (filled, never read) are the oracle gate's `UNDECLARED_ALLOWED`.
    pub struct Fields {
        potion_cost: i32 = "potionCost",
        card_cost: i32 = "cardCost",
        gold_cost: i32 = "goldCost",
        leave_cost: i32 = "leaveCost",
        screen: CurScreen = "screen",
        damage_taken: i32 = "damageTaken",
        gold_earned: i32 = "goldEarned",
        potions: Vec<&'static str> = "potions",
        cards: Vec<&'static str> = "cards",
    }
}

impl EventClass for KnowingSkull {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    /// `potions` and `cards` are null until the constructor sets them; empty lists stand for
    /// them (the constructor runs before anything reads or dumps them).
    fn new_data() -> EventData {
        EventData::KnowingSkull(Fields {
            potion_cost: 0,
            card_cost: 0,
            gold_cost: 0,
            leave_cost: 0,
            screen: CurScreen::Intro1,
            damage_taken: 0,
            gold_earned: 0,
            potions: Vec::new(),
            cards: Vec::new(),
        })
    }

    /// `KnowingSkull()` (:46-61): one button (OPTIONS 0); the four `Reward`s into `options`
    /// (never read); every cost 6; the totals 0; new id lists.
    fn construct(g: &mut Game) {
        intro_page(g);
        let f = Self::f_mut(g);
        f.leave_cost = 6;
        f.card_cost = f.leave_cost;
        f.potion_cost = f.leave_cost;
        f.gold_cost = f.leave_cost;
        f.damage_taken = 0;
        f.gold_earned = 0;
        f.cards = Vec::new();
        f.potions = Vec::new();
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO_1),
    /// through the constructor's own builder ([`intro_page`]). The ASK page (whose first label, 4,
    /// the env's potion rule reads) from the prices' fields; the COMPLETE page has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro1 => intro_page(g),
            CurScreen::Ask => ask_options(g),
            CurScreen::Complete => ev_mut(g).dialog.add_option(8, &[], false),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:64-68): a sound.

    /// `buttonEffect(buttonPressed)` (:71-106). Sounds and body texts are display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro1 => {
                ev_mut(g).dialog.clear_all_dialogs();
                ask_options(g);
                Self::f_mut(g).screen = CurScreen::Ask;
            }
            CurScreen::Ask => match button_pressed {
                0..=2 => obtain_reward(g, button_pressed),
                _ => {
                    let cost = Self::f(g).leave_cost;
                    hp_loss(g, cost);
                    let f = Self::f_mut(g);
                    f.damage_taken = f.damage_taken.wrapping_add(cost);
                    set_leave(g);
                }
            },
            CurScreen::Complete => {
                // logMetric: metrics
                events::open_map(g);
            }
        }
    }
}

/// The four asks (:76-79, :148-152): the potion (OPTIONS 4 with its cost), the gold (5 with 90
/// and its cost), the card (3 with its cost), leaving (7 with its cost), in that order.
fn ask_options(g: &mut Game) {
    let (potion, gold, card, leave) = {
        let f = KnowingSkull::f(g);
        (f.potion_cost, f.gold_cost, f.card_cost, f.leave_cost)
    };
    let e = ev_mut(g);
    e.dialog.add_option(4, &[potion], false);
    e.dialog.add_option(5, &[GOLD_REWARD, gold], false);
    e.dialog.add_option(3, &[card], false);
    e.dialog.add_option(7, &[leave], false);
}

/// `player.damage(new DamageInfo(null, amount, DamageType.HP_LOSS))`.
fn hp_loss(g: &mut Game, amount: i32) {
    let mut info = DamageInfo::new(None, amount, DamageType::HpLoss);
    abstract_player::damage(g, &mut info);
}

/// `obtainReward(slot)` (:108-153): the ask's HP cost lost (HP_LOSS) and raised by 1; slot 0 a
/// potion (`PotionHelper.getRandomPotion()` on `potionRng`, its id recorded, `obtainPotion`,
/// lost with no free slot; with Sozu only its flash, no draw), slot 1 90 gold (the raining gold
/// is display), slot 2 `returnColorlessCard(UNCOMMON).makeCopy()` (the pool's in-place shuffle
/// on `shuffleRng`) obtained through a `ShowCardAndObtainEffect` on `effectList`; then the four
/// asks again with the new costs. `optionsChosen` is metrics.
fn obtain_reward(g: &mut Game, slot: i32) {
    match slot {
        0 => {
            let cost = KnowingSkull::f(g).potion_cost;
            hp_loss(g, cost);
            let f = KnowingSkull::f_mut(g);
            f.damage_taken = f.damage_taken.wrapping_add(cost);
            f.potion_cost = f.potion_cost.wrapping_add(1);
            if abstract_player::has_relic(g, RelicId::Sozu) {
                // getRelic("Sozu").flash(): display
            } else {
                let p = potion_helper::get_random_potion(g);
                KnowingSkull::f_mut(g).potions.push(p.id.java_id());
                abstract_player::obtain_potion(g, p);
            }
        }
        1 => {
            let cost = KnowingSkull::f(g).gold_cost;
            hp_loss(g, cost);
            let f = KnowingSkull::f_mut(g);
            f.damage_taken = f.damage_taken.wrapping_add(cost);
            f.gold_cost = f.gold_cost.wrapping_add(1);
            // RainingGoldEffect: cosmetic
            abstract_player::gain_gold(g, GOLD_REWARD);
            let f = KnowingSkull::f_mut(g);
            f.gold_earned = f.gold_earned.wrapping_add(GOLD_REWARD);
        }
        2 => {
            let cost = KnowingSkull::f(g).card_cost;
            hp_loss(g, cost);
            let f = KnowingSkull::f_mut(g);
            f.damage_taken = f.damage_taken.wrapping_add(cost);
            f.card_cost = f.card_cost.wrapping_add(1);
            let returned = abstract_dungeon::return_colorless_card(g, CardRarity::Uncommon);
            let copy = abstract_card::make_copy_in(g, abstract_card::CardAt::Arena(returned));
            let c = g.cards.push(copy);
            let id = g.cards[c].id.java_id();
            KnowingSkull::f_mut(g).cards.push(id);
            events::obtain_in_effect_list(g, c);
        }
        // logger.info("This should never happen.")
        _ => {}
    }
    ev_mut(g).dialog.clear_all_dialogs();
    ask_options(g);
}

/// `setLeave()` (:155-160): one button (OPTIONS 8), `screen = COMPLETE`.
fn set_leave(g: &mut Game) {
    let e = ev_mut(g);
    e.dialog.clear_all_dialogs();
    e.dialog.add_option(8, &[], false);
    KnowingSkull::f_mut(g).screen = CurScreen::Complete;
}

/// The constructor's button (`KnowingSkull()`, :48): one (OPTIONS 0). [`KnowingSkull::
/// construct`]'s and [`KnowingSkull::relabel`]'s.
fn intro_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(0, &[], false);
}
