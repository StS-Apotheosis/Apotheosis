//! Java: com/megacrit/cardcrawl/events/beyond/Falling.java — after a first page, lose a skill, a
//! power or an attack of the deck, each picked at construction on `miscRng` (one per type the
//! unbottled deck holds) and named on the second page; with none of the three, only a way on.
//!
//! **Hidden until the second page:** the three picked cards (`attackCard`, `skillCard`,
//! `powerCard`) are drawn in the constructor and first named by the CHOICE page's buttons (:69-85);
//! the INTRO page shows one button (OPTIONS 0). So the determinizer picks them again while the
//! screen is INTRO ([`EventClass::determinize`]); whether each type exists (`attack`, `skill`,
//! `power`) is the deck's, public. From the CHOICE page on, the cards are public (the rows name
//! them, [`EventClass::options`]).

use crate::canonical::fields::DeckCard;
use crate::cards::{Card, CardRef, card_group};
use crate::events::{
    self, EventClass, EventData, EventType, Named, OptionRow, Picker, Relabelled, ev_mut,
};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::EventId;
use crate::{rng, site};

/// `Falling`.
pub struct Falling;

/// The generated id the class registers under (`EventId::Falling`).
pub const ID: EventId = EventId::Falling;

crate::java_enum! {
    /// `Falling.CurScreen` (:133-137).
    pub enum CurScreen { Intro = "INTRO", Choice = "CHOICE", Result = "RESULT" }
}

crate::java_fields! {
    /// J:events/beyond/Falling.java:21-27. The three cards are master-deck cards held by
    /// reference (`CardHelper.returnCardOfType` on the deck, :42-57); the chosen one stays in its
    /// field after `masterDeck.removeCard` (:96-118), so each is a [`DeckCard`] (We Meet Again's
    /// `cardOption`), canonical type `card`.
    pub struct Fields {
        screen: CurScreen = "screen",
        attack: bool = "attack",
        skill: bool = "skill",
        power: bool = "power",
        attack_card: DeckCard = "attackCard",
        skill_card: DeckCard = "skillCard",
        power_card: DeckCard = "powerCard",
    }
}

impl EventClass for Falling {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    const HIDDEN_PREROLL: bool = true;
    type Fields = Fields;

    /// The cards are null until `setCards()` (and stay null for a type the deck lacks).
    fn new_data() -> EventData {
        EventData::Falling(Fields {
            screen: CurScreen::Intro,
            attack: false,
            skill: false,
            power: false,
            attack_card: DeckCard::None,
            skill_card: DeckCard::None,
            power_card: DeckCard::None,
        })
    }

    /// `Falling()` (:29-33): `setCards()`, one button (OPTIONS 0).
    fn construct(g: &mut Game) {
        set_cards(g);
        intro_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (INTRO, the
    /// picked cards hidden and named nowhere), through the constructor's own builder
    /// ([`intro_page`]). The CHOICE page through the button's own builder ([`card_page`], from the
    /// cards the constructor picked: no draw); the RESULT page is [`EventClass::page_under`]'s.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen {
            CurScreen::Intro => intro_page(g),
            CurScreen::Choice => card_page(g),
            _ => return Err("unexpected dialog page"),
        }
        Ok(Relabelled::Exact)
    }

    /// Not Java (the state reader; [`EventClass::page_under`]): the RESULT page, once the card is
    /// gone.
    fn page_under(g: &Game) -> Result<Option<(i32, Picker)>, &'static str> {
        Ok((Self::f(g).screen == CurScreen::Result).then_some((7, Picker::Closed)))
    }

    // `onEnterRoom()` (:36-40): a sound.

    /// The RL env's rows (DESIGN §7.4): the dialog's buttons, and on the CHOICE page the card each
    /// enabled button names: "<OPTIONS[1]> <skillCard.name>" with the card's
    /// `makeStatEquivalentCopy()` as its preview (:70; OPTIONS 3 the power's, :76; OPTIONS 5 the
    /// attack's, :82: the name and the preview show its upgrades).
    fn options(g: &Game, out: &mut Vec<OptionRow>) {
        events::dialog_options(g, out);
        let f = Self::f(g);
        if f.screen != CurScreen::Choice {
            return;
        }
        for o in out.iter_mut() {
            let card = match o.label {
                1 => f.skill_card,
                3 => f.power_card,
                5 => f.attack_card,
                _ => continue,
            };
            o.names = card
                .master()
                .and_then(|uid| card_group::master_card(g, uid))
                .map(|c| Named::Card {
                    id: c.id,
                    upgrades: c.times_upgraded,
                });
        }
    }

    /// The removed card (traversal step 9b; canonical_state.md §5.1): the field keeps Java's
    /// object after `masterDeck.removeCard`.
    fn held_cards(g: &Game, visit: &mut dyn FnMut(CardRef)) {
        let f = Self::f(g);
        for c in [f.attack_card, f.skill_card, f.power_card] {
            if let Some(c) = c.held() {
                visit(c);
            }
        }
    }

    /// The cards picked again on the determinized `miscRng` while the INTRO page hides them (the
    /// module docs), by `setCards()` itself.
    fn determinize(g: &mut Game) {
        if Self::f(g).screen == CurScreen::Intro {
            set_cards(g);
        }
    }

    /// `buttonEffect(buttonPressed)` (:60-123). The body texts, the PurgeCardEffects and the
    /// metrics are display.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen {
            CurScreen::Intro => {
                card_page(g);
                Self::f_mut(g).screen = CurScreen::Choice;
            }
            CurScreen::Choice => {
                Self::f_mut(g).screen = CurScreen::Result;
                let e = ev_mut(g);
                e.dialog.clear_all_dialogs();
                e.dialog.add_option(7, &[], false);
                match button_pressed {
                    0 => {
                        let f = Self::f(g);
                        if !f.skill && !f.power && !f.attack {
                            // logMetricIgnored: metrics
                        } else {
                            let c = remove(g, f.skill_card);
                            Self::f_mut(g).skill_card = c;
                        }
                    }
                    1 => {
                        let c = remove(g, Self::f(g).power_card);
                        Self::f_mut(g).power_card = c;
                    }
                    2 => {
                        let c = remove(g, Self::f(g).attack_card);
                        Self::f_mut(g).attack_card = c;
                    }
                    _ => {}
                }
            }
            CurScreen::Result => events::open_map(g),
        }
    }
}

/// `setCards()` (:42-57): whether the unbottled deck holds an attack, a skill, a power
/// (`CardHelper.hasCardWithType`), then one card of each type it holds, in that order
/// (`CardHelper.returnCardOfType(type, miscRng)`).
fn set_cards(g: &mut Game) {
    let attack = has_card_with_type(g, CardType::Attack);
    let skill = has_card_with_type(g, CardType::Skill);
    let power = has_card_with_type(g, CardType::Power);
    let attack_card = if attack {
        return_card_of_type(g, CardType::Attack)
    } else {
        Falling::f(g).attack_card
    };
    let skill_card = if skill {
        return_card_of_type(g, CardType::Skill)
    } else {
        Falling::f(g).skill_card
    };
    let power_card = if power {
        return_card_of_type(g, CardType::Power)
    } else {
        Falling::f(g).power_card
    };
    let f = Falling::f_mut(g);
    f.attack = attack;
    f.skill = skill;
    f.power = power;
    f.attack_card = attack_card;
    f.skill_card = skill_card;
    f.power_card = power_card;
}

/// A card of `getGroupWithoutBottledCards(masterDeck)` (J:cards/CardGroup.java:1155-1165, as
/// [`card_group::without_bottled_cards`] filters) whose `type` is `ty`.
fn unbottled_of_type(c: &Card, ty: CardType) -> bool {
    !c.in_bottle_flame && !c.in_bottle_lightning && !c.in_bottle_tornado && c.card_type() == ty
}

/// `CardHelper.hasCardWithType(type)` (J:helpers/CardHelper.java:83-91): a card of `type` in the
/// master deck without its bottled cards.
fn has_card_with_type(g: &Game, ty: CardType) -> bool {
    g.player
        .master_deck
        .iter()
        .any(|c| unbottled_of_type(c, ty))
}

/// `CardHelper.returnCardOfType(type, rng)` (J:helpers/CardHelper.java:93-103): the unbottled
/// master-deck cards of `type` in deck order, one removed from that list at
/// `rng.random(size − 1)` and returned (the deck's card itself). Counted and indexed in place
/// (no list: the determinizer allocates nothing).
fn return_card_of_type(g: &mut Game, ty: CardType) -> DeckCard {
    let n = g
        .player
        .master_deck
        .iter()
        .filter(|c| unbottled_of_type(c, ty))
        .count();
    let k = rng!(
        g,
        MiscRng.random(n as i32 - 1),
        site!("CardHelper#returnCardOfType")
    );
    let uid = g
        .player
        .master_deck
        .iter()
        .filter(|c| unbottled_of_type(c, ty))
        .nth(k as usize)
        .expect("random(n - 1) is below n")
        .uid;
    DeckCard::Master(uid)
}

/// `masterDeck.removeCard(card)` for a picked card, which the field then holds as the removed
/// object (an arena card, [`card_group::master_deck_take_card`]).
fn remove(g: &mut Game, card: DeckCard) -> DeckCard {
    match card
        .master()
        .and_then(|uid| card_group::master_deck_take_card(g, uid))
    {
        Some(held) => DeckCard::Held(held),
        None => card,
    }
}

/// The constructor's button (`Falling()`, :32): one (OPTIONS 0). [`Falling::construct`]'s and
/// [`Falling::relabel`]'s.
fn intro_page(g: &mut Game) {
    ev_mut(g).dialog.add_option(0, &[], false);
}

/// Name the available card types without drawing new cards.
fn card_page(g: &mut Game) {
    let f = Falling::f(g);
    let (attack, skill, power) = (f.attack, f.skill, f.power);
    let e = ev_mut(g);
    e.dialog.clear_all_dialogs();
    if !skill && !power && !attack {
        e.dialog.add_option(8, &[], false);
    } else {
        // Each card's name and `makeStatEquivalentCopy()` preview: text and display
        // (the rows name the card, `options`).
        if skill {
            e.dialog.add_option(1, &[], false);
        } else {
            e.dialog.add_option(2, &[], true);
        }
        if power {
            e.dialog.add_option(3, &[], false);
        } else {
            e.dialog.add_option(4, &[], true);
        }
        if attack {
            e.dialog.add_option(5, &[], false);
        } else {
            e.dialog.add_option(6, &[], true);
        }
    }
}
