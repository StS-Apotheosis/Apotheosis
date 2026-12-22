//! Java: com/megacrit/cardcrawl/events/shrines/WeMeetAgain.java — give a potion, 50-150 gold or
//! a non-basic card (each rolled at construction on `miscRng`) for a random screenless relic, or
//! leave. While this event is the room's, no potion can be discarded (`AbstractPotion.canDiscard`,
//! J:potions/AbstractPotion.java:379-381).

use crate::canonical::fields::DeckCard;
use crate::cards::CardRef;
use crate::cards::card_group;
use crate::characters::abstract_player;
use crate::dungeons::abstract_dungeon;
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::enums::{CardRarity, CardType};
use crate::generated::ids::{EventId, PotionId, RelicId};
use crate::rng::{JavaUtilRandom, java_shuffle};
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `WeMeetAgain`.
pub struct WeMeetAgain;

/// The generated id the class registers under (`EventId::WeMeetAgain`).
pub const ID: EventId = EventId::WeMeetAgain;

crate::java_enum! {
    /// `WeMeetAgain.CUR_SCREEN` (:135-138).
    pub enum CurScreen { Intro = "INTRO", Complete = "COMPLETE" }
}

crate::java_fields! {
    /// The instance fields (:25-30) in javap order (`MAX_GOLD` is static). `potionOption` is the
    /// player's potion offered (an `AbstractPotion` reference Java keeps after `removePotion`):
    /// its id is the declared `potion` field, its slot the port's handle for the removal.
    /// `cardOption` is the master-deck card offered, kept in the arena once it is given away
    /// (`DeckCard`).
    pub struct Fields {
        potion_option: Option<PotionId> = "potionOption",
        potion_slot: Option<usize> = "potionOption" [rust_only],
        card_option: DeckCard = "cardOption",
        gold_amount: i32 = "goldAmount",
        given_relic: Option<RelicId> = "givenRelic",
        screen: CurScreen = "screen",
    }
}

impl EventClass for WeMeetAgain {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::WeMeetAgain(Fields {
            potion_option: None,
            potion_slot: None,
            card_option: DeckCard::None,
            gold_amount: 0,
            given_relic: None,
            screen: CurScreen::Intro,
        })
    }

    /// `WeMeetAgain()` (:32-56): the potion (`player.getRandomPotion()`), the gold
    /// (`getGoldAmount()`, :75-81) and the card (`getRandomNonBasicCard()`, :58-73) in Java's
    /// order of draws, then the page they build ([`intro_page`]; its buttons draw nothing, so
    /// building them after the three draws is the interleaved constructor's result).
    fn construct(g: &mut Game) {
        let potion = abstract_player::get_random_potion(g);
        let id = potion.and_then(|s| g.player.potions[s].as_ref().map(|p| p.id));
        let f = Self::f_mut(g);
        f.potion_slot = potion;
        f.potion_option = id;
        let gold_amount = gold_amount(g);
        Self::f_mut(g).gold_amount = gold_amount;
        let card = random_non_basic_card(g);
        Self::f_mut(g).card_option = card.map_or(DeckCard::None, DeckCard::Master);
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO),
    /// through the constructor's own builder ([`intro_page`], from the fields), and the offered
    /// potion's slot (`[rust_only]`: Java keeps the object, the state its id): the one slot that
    /// holds that id. No input of the page moves the potions (`canUse` and `canDiscard` are false
    /// while this event is the room's, J:potions/AbstractPotion.java:379-393, and the overrides of
    /// the potions usable outside a fight, e.g. FruitJuice.java:34-38), so the slot is the
    /// constructor's when the id is held once; two potions of the id leave Java's pick out of the
    /// state (refused), as does an offered id no slot holds. The COMPLETE page has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        if Self::f(g).screen == CurScreen::Complete {
            ev_mut(g).dialog.add_option(8, &[], false);
            return Ok(Relabelled::Exact);
        }
        let slot = match Self::f(g).potion_option {
            None => None,
            Some(id) => {
                let mut held = g
                    .player
                    .potions
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.as_ref().is_some_and(|p| p.id == id))
                    .map(|(s, _)| s);
                match (held.next(), held.next()) {
                    (Some(s), None) => Some(s),
                    (None, _) => return Err("the offered potion is not held"),
                    (Some(_), Some(_)) => {
                        return Err(
                            "two potions of the offered id: Java's pick is not in the state",
                        );
                    }
                }
            }
        };
        Self::f_mut(g).potion_slot = slot;
        intro_page(g);
        Ok(Relabelled::Exact)
    }

    /// The RL env's rows (DESIGN §7.4): the dialog's buttons, and on the INTRO page what the two
    /// give buttons name: "[Give Potion] Lose <potionOption.name>" (OPTIONS 0, :34-36) and "[Give
    /// Card] Lose <cardOption.name>" with the card's `makeStatEquivalentCopy()` as its preview
    /// (OPTIONS 4, :48-50: the name and the preview show its upgrades).
    fn options(g: &Game, out: &mut Vec<events::OptionRow>) {
        events::dialog_options(g, out);
        let f = Self::f(g);
        if f.screen != CurScreen::Intro {
            return;
        }
        for o in out.iter_mut() {
            o.names = match o.label {
                0 => f.potion_option.map(events::Named::Potion),
                4 => f
                    .card_option
                    .master()
                    .and_then(|uid| card_group::master_card(g, uid))
                    .map(|c| events::Named::Card {
                        id: c.id,
                        upgrades: c.times_upgraded,
                    }),
                _ => None,
            };
        }
    }

    /// The given-away `cardOption` (traversal step 9b; canonical_state.md §5.1).
    fn held_cards(g: &Game, visit: &mut dyn FnMut(CardRef)) {
        if let Some(c) = Self::f(g).card_option.held() {
            visit(c);
        }
    }

    /// `buttonEffect(buttonPressed)` (:84-121).
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                Self::f_mut(g).screen = CurScreen::Complete;
                match button_pressed {
                    0 => {
                        if let Some(slot) = Self::f(g).potion_slot {
                            abstract_player::remove_potion(g, slot);
                        }
                        relic_reward(g);
                    }
                    1 => {
                        let gold = Self::f(g).gold_amount;
                        abstract_player::lose_gold(g, gold);
                        relic_reward(g);
                    }
                    2 => {
                        // PurgeCardEffect: display. `masterDeck.removeCard(cardOption)`: the
                        // field keeps Java's object, so the removed value moves into the arena
                        // (an event-held card, `held_cards`), sharing the handle of a Bottled
                        // relic that holds the same object.
                        if let Some(c) = Self::f(g).card_option.master()
                            && let Some(held) = card_group::master_deck_take_card(g, c)
                        {
                            Self::f_mut(g).card_option = DeckCard::Held(held);
                        }
                        relic_reward(g);
                    }
                    _ => {
                        // screen shake, sound: cosmetic
                    }
                }
                let e = ev_mut(g);
                e.dialog.update_option(0, 8, &[], false);
                e.dialog.clear_remaining_options();
            }
            CurScreen::Complete => events::open_map(g),
        }
    }
}

/// The constructor's buttons (:34-55), from the fields: give the potion (OPTIONS 0, its name),
/// else the disabled 1; give the gold (OPTIONS 2 with the amount), else the disabled 3; give the
/// card (OPTIONS 4, its name and preview), else the disabled 5; leave (7).
/// [`WeMeetAgain::construct`]'s and [`WeMeetAgain::relabel`]'s.
fn intro_page(g: &mut Game) {
    let f = WeMeetAgain::f(g);
    let (potion, gold_amount) = (f.potion_option.is_some(), f.gold_amount);
    let card = f.card_option.master().is_some();
    let d = &mut ev_mut(g).dialog;
    if potion {
        d.add_option(0, &[], false);
    } else {
        d.add_option(1, &[], true);
    }
    if gold_amount != 0 {
        d.add_option(2, &[gold_amount], false);
    } else {
        d.add_option(3, &[], true);
    }
    if card {
        // `cardOption.makeStatEquivalentCopy()` as the preview: display.
        d.add_option(4, &[], false);
    } else {
        d.add_option(5, &[], true);
    }
    d.add_option(7, &[], false);
}

/// `getRandomNonBasicCard()` (:58-73): the master-deck cards neither BASIC nor a CURSE, shuffled
/// with `new Random(miscRng.randomLong())`; the first, or none.
fn random_non_basic_card(g: &mut Game) -> Option<u32> {
    let mut list: Vec<u32> = g
        .player
        .master_deck
        .iter()
        .filter(|c| c.def().rarity != CardRarity::Basic && c.card_type() != CardType::Curse)
        .map(|c| c.uid)
        .collect();
    if list.is_empty() {
        return None;
    }
    let seed = rng!(
        g,
        MiscRng.random_long(),
        site!("WeMeetAgain#getRandomNonBasicCard")
    );
    java_shuffle(&mut list, &mut JavaUtilRandom::new(seed));
    Some(list[0])
}

/// `getGoldAmount()` (:75-81): 0 below 50 gold; `miscRng.random(50, 150)` above 150, else
/// `random(50, gold)`.
fn gold_amount(g: &mut Game) -> i32 {
    let gold = g.player.c.gold;
    if gold < 50 {
        0
    } else if gold > 150 {
        rng!(
            g,
            MiscRng.random_range(50, 150),
            site!("WeMeetAgain#getGoldAmount")
        )
    } else {
        rng!(
            g,
            MiscRng.random_range(50, gold),
            site!("WeMeetAgain#getGoldAmount")
        )
    }
}

/// `relicReward()` (:123-126).
fn relic_reward(g: &mut Game) {
    let tier = abstract_dungeon::return_random_relic_tier(g);
    let r = abstract_dungeon::return_random_screenless_relic(g, tier);
    WeMeetAgain::f_mut(g).given_relic = Some(r.id);
    abstract_room::spawn_relic_and_obtain(g, r);
}
