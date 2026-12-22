//! Java: com/megacrit/cardcrawl/events/shrines/Designer.java — the one-time shrine of Acts 2-3
//! (`getShrine` with 75 gold, J:dungeons/AbstractDungeon.java:2036-2039): after a first page,
//! pay to upgrade (one card from a grid, or two at random), to clean up (remove one card, or
//! transform two), for the full service (remove one, upgrade one at random), or be punched for a
//! few HP. The prices and the HP rise at A15.
//!
//! **Hidden until the second page:** which of the two forms the adjustment and the clean-up take
//! (`adjustmentUpgradesOne`, `cleanUpRemovesCards`, two `miscRng.randomBoolean()` in the
//! constructor, :42-43) is first shown by the MAIN page's labels (:168-196: "upgrade 1" ends in
//! OPTIONS 9, "upgrade 2 at random" in OPTIONS 7, 2, 8; "remove" in OPTIONS 10, "transform 2" in
//! OPTIONS 11, 2, 12); the INTRO page shows one button (OPTIONS 0). The determinizer draws them
//! again while the screen is INTRO ([`EventClass::determinize`]). On the MAIN page the rows tell
//! the forms apart by the numbers their text carries: the price alone, or the price and the 2.

use crate::cards::damage_info::DamageInfo;
use crate::cards::{abstract_card, card_group};
use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Picker, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::EventId;
use crate::rng::{JavaUtilRandom, Stream, java_shuffle};
use crate::screens::grid_select_screen;
use crate::{rng, site};

/// `Designer`.
pub struct Designer;

/// The generated id the class registers under (`EventId::Designer`).
pub const ID: EventId = EventId::Designer;

/// `GOLD_REQ` (:28): `getShrine`'s condition.
pub const GOLD_REQ: i32 = 75;

crate::java_enum! {
    /// `Designer.CurrentScreen` (:326-330).
    pub enum CurrentScreen { Intro = "INTRO", Main = "MAIN", Done = "DONE" }
}

crate::java_enum! {
    /// `Designer.OptionChosen` (:332-338).
    pub enum OptionChosen { Upgrade = "UPGRADE", Remove = "REMOVE", RemoveAndUpgrade = "REMOVE_AND_UPGRADE", Transform = "TRANSFORM", None = "NONE" }
}

crate::java_fields! {
    /// J:events/shrines/Designer.java:26-36 in javap order (`GOLD_REQ`, `UPG_AMT`, `REMOVE_AMT`
    /// are static).
    pub struct Fields {
        cur_screen: CurrentScreen = "curScreen",
        option: Option<OptionChosen> = "option",
        adjustment_upgrades_one: bool = "adjustmentUpgradesOne",
        clean_up_removes_cards: bool = "cleanUpRemovesCards",
        adjust_cost: i32 = "adjustCost",
        clean_up_cost: i32 = "cleanUpCost",
        full_service_cost: i32 = "fullServiceCost",
        hp_loss: i32 = "hpLoss",
    }
}

impl EventClass for Designer {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    const HIDDEN_PREROLL: bool = true;
    type Fields = Fields;

    /// `option = null` until the constructor's second line.
    fn new_data() -> EventData {
        EventData::Designer(Fields {
            cur_screen: CurrentScreen::Intro,
            option: None,
            adjustment_upgrades_one: false,
            clean_up_removes_cards: false,
            adjust_cost: 0,
            clean_up_cost: 0,
            full_service_cost: 0,
            hp_loss: 0,
        })
    }

    /// `Designer()` (:38-55): one button (OPTIONS 0); `option = NONE`; the two forms on
    /// `miscRng`; the prices and the punch's HP (40/60/90 and 3; 50/75/110 and 5 at A15+).
    fn construct(g: &mut Game) {
        intro_page(g);
        Self::f_mut(g).option = Some(OptionChosen::None);
        roll_forms(g);
        let (adjust, clean_up, full, hp) = if g.ascension_level >= 15 {
            (50, 75, 110, 5)
        } else {
            (40, 60, 90, 3)
        };
        let f = Self::f_mut(g);
        f.adjust_cost = adjust;
        f.clean_up_cost = clean_up;
        f.full_service_cost = full;
        f.hp_loss = hp;
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`]; the forms it hides and the prices are
    /// the fields'). The MAIN page through the button's own builder; the DONE page and the card
    /// grids over it are [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).cur_screen {
            CurrentScreen::Intro => intro_page(g),
            CurrentScreen::Main => service_page(g),
            _ => return Err("unexpected dialog page"),
        }
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the DONE page and the grid of the
    /// service bought.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        let f = Self::f(g);
        let picker = match f.option {
            Some(OptionChosen::Upgrade) => Picker::Upgrade,
            Some(OptionChosen::Remove | OptionChosen::RemoveAndUpgrade) => Picker::Purge,
            Some(OptionChosen::Transform) => Picker::Pair,
            _ => Picker::Closed,
        };
        Ok((f.cur_screen == CurrentScreen::Done).then_some((14, picker)))
    }

    /// The two forms drawn again on the determinized `miscRng` while the INTRO page hides them
    /// (the module docs), as the constructor draws them.
    fn determinize(g: &mut Game) {
        if Self::f(g).cur_screen == CurrentScreen::Intro {
            roll_forms(g);
        }
    }

    /// `update()` (:58-160) after `super.update()`: the chosen service's grid poll, once the grid
    /// closed with its pick. The sounds, the PurgeCardEffects, the ShowCardBrieflyEffects, the
    /// UpgradeShineEffects, `bottledCardUpgradeCheck` (a relic's description) and the metrics are
    /// display.
    fn update(g: &mut Game) {
        let option = Self::f(g).option;
        let picked = !g.ui.is_screen_up && !g.ui.grid.deck_selected.is_empty();
        match option {
            Some(OptionChosen::Remove) if picked => {
                let c = events::deck_selected_uid(g, 0);
                card_group::master_deck_remove_card(g, c);
                g.ui.grid.deck_selected.clear();
                Self::f_mut(g).option = Some(OptionChosen::None);
            }
            Some(OptionChosen::RemoveAndUpgrade) if picked => {
                let c = events::deck_selected_uid(g, 0);
                card_group::master_deck_remove_card(g, c);
                g.ui.grid.deck_selected.clear();
                // :81-99 the upgradable cards shuffled with `new Random(miscRng.randomLong())`,
                // the first upgraded.
                let mut upgradable = card_group::master_deck_upgradable(g);
                let seed = rng!(g, MiscRng.random_long(), site!("Designer#update"));
                java_shuffle(&mut upgradable, &mut JavaUtilRandom::new(seed));
                if let Some(&i) = upgradable.first() {
                    abstract_card::upgrade_in(g, abstract_card::CardAt::Master(i));
                }
                Self::f_mut(g).option = Some(OptionChosen::None);
            }
            Some(OptionChosen::Transform) if picked => {
                // :108-143 each picked card removed, transformed on `miscRng` and its result
                // obtained through `effectsQueue`, in pick order (the uids first: the deck's
                // indices move with each removal).
                let uids = events::deck_selected_uids(g);
                let n = if uids.len() == 2 { 2 } else { 1 };
                for &uid in &uids[..n] {
                    if let Some(card) = card_group::master_card(g, uid).cloned() {
                        card_group::master_deck_remove_card(g, uid);
                        if let Some(t) =
                            abstract_dungeon::transform_card(g, &card, false, Stream::MiscRng)
                        {
                            events::obtain_in_effects_queue(g, t);
                        }
                    }
                }
                g.ui.grid.deck_selected.clear();
                Self::f_mut(g).option = Some(OptionChosen::None);
            }
            Some(OptionChosen::Upgrade) if picked => {
                let c = events::deck_selected_uid(g, 0);
                if let Some(i) = card_group::master_card_index(g, c) {
                    abstract_card::upgrade_in(g, abstract_card::CardAt::Master(i));
                }
                g.ui.grid.deck_selected.clear();
                Self::f_mut(g).option = Some(OptionChosen::None);
            }
            _ => {}
        }
    }

    /// `buttonEffect(buttonPressed)` (:163-272). The body texts, the image and the sound are
    /// display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).cur_screen {
            CurrentScreen::Intro => {
                service_page(g);
                Self::f_mut(g).cur_screen = CurrentScreen::Main;
            }
            CurrentScreen::Main => {
                match button_pressed {
                    0 => {
                        let adjust = Self::f(g).adjust_cost;
                        abstract_player::lose_gold(g, adjust);
                        if Self::f(g).adjustment_upgrades_one {
                            Self::f_mut(g).option = Some(OptionChosen::Upgrade);
                            let cards = card_group::master_deck_upgradable(g);
                            grid_select_screen::open_master_deck(
                                g, cards, 1, true, false, false, false,
                            );
                        } else {
                            upgrade_two_random_cards(g);
                        }
                    }
                    1 => {
                        let clean_up = Self::f(g).clean_up_cost;
                        abstract_player::lose_gold(g, clean_up);
                        let cards = events::purgeable_without_bottled(g);
                        if Self::f(g).clean_up_removes_cards {
                            Self::f_mut(g).option = Some(OptionChosen::Remove);
                            grid_select_screen::open_master_deck(
                                g, cards, 1, false, false, false, true,
                            );
                        } else {
                            Self::f_mut(g).option = Some(OptionChosen::Transform);
                            grid_select_screen::open_master_deck(
                                g, cards, 2, false, false, false, false,
                            );
                        }
                    }
                    2 => {
                        let full = Self::f(g).full_service_cost;
                        abstract_player::lose_gold(g, full);
                        Self::f_mut(g).option = Some(OptionChosen::RemoveAndUpgrade);
                        let cards = events::purgeable_without_bottled(g);
                        grid_select_screen::open_master_deck(
                            g, cards, 1, false, false, false, true,
                        );
                    }
                    3 => {
                        let hp = Self::f(g).hp_loss;
                        let mut info = DamageInfo::new(None, hp, DamageType::HpLoss);
                        abstract_player::damage(g, &mut info);
                    }
                    _ => {}
                }
                let e = ev_mut(g);
                e.dialog.update_option(0, 14, &[], false);
                e.dialog.clear_remaining_options();
                Self::f_mut(g).cur_screen = CurrentScreen::Done;
            }
            CurrentScreen::Done => events::open_map(g),
        }
    }
}

/// The constructor's button (`Designer()`, :40): OPTIONS 0. [`Designer::construct`]'s and
/// [`Designer::relabel`]'s.
fn intro_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(0, &[], false);
}

/// The constructor's two forms (:42-43): `adjustmentUpgradesOne`, then `cleanUpRemovesCards`,
/// each `miscRng.randomBoolean()`.
fn roll_forms(g: &mut Game) {
    let upgrades_one = rng!(g, MiscRng.random_boolean(), site!("Designer#<init>"));
    let removes = rng!(g, MiscRng.random_boolean(), site!("Designer#<init>"));
    let f = Designer::f_mut(g);
    f.adjustment_upgrades_one = upgrades_one;
    f.clean_up_removes_cards = removes;
}

/// `CardGroup.getGroupWithoutBottledCards(masterDeck).size()` (J:cards/CardGroup.java:1155-1165).
fn unbottled_deck_size(g: &Game) -> usize {
    g.player
        .master_deck
        .iter()
        .filter(|c| !c.in_bottle_flame && !c.in_bottle_lightning && !c.in_bottle_tornado)
        .count()
}

/// `upgradeTwoRandomCards()` (:274-319): the upgradable master-deck cards shuffled with
/// `new Random(miscRng.randomLong())` (drawn even when there is none); the first one, or the
/// first two, upgraded.
fn upgrade_two_random_cards(g: &mut Game) {
    let mut upgradable = card_group::master_deck_upgradable(g);
    let seed = rng!(
        g,
        MiscRng.random_long(),
        site!("Designer#upgradeTwoRandomCards")
    );
    java_shuffle(&mut upgradable, &mut JavaUtilRandom::new(seed));
    let n = upgradable.len().min(2);
    for &i in &upgradable[..n] {
        abstract_card::upgrade_in(g, abstract_card::CardAt::Master(i));
    }
}

/// Rebuild the visible options from the stored fields, including their original costs.
fn service_page(g: &mut Game) {
    let f = Designer::f(g);
    let (upgrades_one, removes) = (f.adjustment_upgrades_one, f.clean_up_removes_cards);
    let (adjust, clean_up, full, hp) = (
        f.adjust_cost,
        f.clean_up_cost,
        f.full_service_cost,
        f.hp_loss,
    );
    let gold = g.player.c.gold;
    let upgradable = card_group::master_has_upgradable_cards(g);
    let unbottled = unbottled_deck_size(g);
    let e = ev_mut(g);
    // `removeDialogOption(0)`, then `updateDialogOption(0, …)` on the empty list
    // adds the button (GenericEventDialog :247-305).
    e.dialog.remove_option(0);
    let no_adjust = gold < adjust || !upgradable;
    if upgrades_one {
        e.dialog.update_option(0, 1, &[adjust], no_adjust);
    } else {
        e.dialog.update_option(0, 1, &[adjust, 2], no_adjust);
    }
    if removes {
        e.dialog
            .add_option(2, &[clean_up], gold < clean_up || unbottled == 0);
    } else {
        e.dialog
            .add_option(2, &[clean_up, 2], gold < clean_up || unbottled < 2);
    }
    e.dialog
        .add_option(3, &[full], gold < full || unbottled == 0);
    e.dialog.add_option(4, &[hp], false);
}
