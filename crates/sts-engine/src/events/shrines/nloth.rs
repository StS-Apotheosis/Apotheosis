//! Java: com/megacrit/cardcrawl/events/shrines/Nloth.java — the one-time shrine of TheCity
//! (`getShrine` with two relics, J:dungeons/AbstractDungeon.java:2052-2055): trade one of two of the
//! player's relics, picked at construction (`miscRng`) and named on the buttons, for N'loth's Gift
//! (with the Gift already held: keep the relic and get a Circlet); or leave.
//!
//! Nothing is hidden: the two relics are named on the INTRO page's buttons (the rows carry them,
//! [`EventClass::options`]).
//!
//! **The fields are Java's relic objects** ([`EventRelic`]): a choice the trade removed stays in
//! its field with its counter and flags as `loseRelic` left them (the dump records it, not a fresh
//! copy); the gift is a new object until it is obtained. A player holding two copies of a chosen
//! relic: Java's field is one object, `loseRelic` removes the last copy by id, so the other
//! choice may stay held; [`EventRelic::Held`]'s copy index follows that exactly.

use crate::canonical::fields::EventRelic;
use crate::cards::CardRef;
use crate::characters::abstract_player;
use crate::events::{self, EventClass, EventData, EventType, Named, OptionRow, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{EventId, RelicId};
use crate::relics::{self, Relic};
use crate::rng::{JavaUtilRandom, java_shuffle};
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `Nloth` (`N'loth`).
pub struct Nloth;

/// The generated id the class registers under (`EventId::Nloth`).
pub const ID: EventId = EventId::Nloth;

crate::java_fields! {
    /// J:events/shrines/Nloth.java:25-28 in javap order. `screenNum` is the class's own,
    /// shadowing the base field.
    pub struct Fields {
        screen_num: i32 = "screenNum",
        choice1: EventRelic = "choice1",
        choice2: EventRelic = "choice2",
        gift: EventRelic = "gift",
        lost_card: Option<CardRef> = "choice1" [rust_only],
    }
}

impl EventClass for Nloth {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Nloth(Fields {
            screen_num: 0,
            choice1: EventRelic::None,
            choice2: EventRelic::None,
            gift: EventRelic::None,
            lost_card: None,
        })
    }

    /// `Nloth()` (:30-41): a copy of `player.relics` shuffled with `new
    /// Random(miscRng.randomLong())`, its first two the choices; `gift = new NlothsGift()`; trade
    /// the first (OPTIONS 0, its name and a N'loth's Gift preview), the second (OPTIONS 0 too),
    /// leave (2).
    fn construct(g: &mut Game) {
        // The relics as (index in `player.relics`), shuffled as Java shuffles the objects.
        let mut order: Vec<usize> = (0..g.player.relics.len()).collect();
        let seed = rng!(g, MiscRng.random_long(), site!("Nloth#<init>"));
        java_shuffle(&mut order, &mut JavaUtilRandom::new(seed));
        let choice1 = held(g, order[0]);
        let choice2 = held(g, order[1]);
        let f = Self::f_mut(g);
        f.choice1 = choice1;
        f.choice2 = choice2;
        f.gift = EventRelic::Object(Box::new(Relic::make_copy(RelicId::NlothsGift)));
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]; the relics the
    /// buttons name are the fields', [`EventClass::options`]). `lost_card` loads at its INTRO value
    /// (none: only a trade sets it). The page after a trade or a leave has one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 => first_page(g),
            1 => ev_mut(g).dialog.add_option(2, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:44-48): a sound.

    /// The card a traded Bottled relic holds after it left the master deck (We Meet Again gave it
    /// away: `DeckCard::Held`), which no relic list reaches once the relic is lost: the jar's
    /// writer numbers it when it serialises the field that holds the lost relic (`Canon.card`
    /// appends an unreached card), after every holder of the traversal, as this last holder does.
    /// Set only when a field holds the lost object (`trade`).
    fn held_cards(g: &Game, visit: &mut dyn FnMut(CardRef)) {
        if let Some(c) = Self::f(g).lost_card {
            visit(c);
        }
    }

    /// The RL env's rows (DESIGN §7.4): the dialog's buttons, and on the INTRO page the relic each
    /// trade button names ("OPTIONS[0] + choice.name + OPTIONS[1]", :38-39).
    fn options(g: &Game, out: &mut Vec<OptionRow>) {
        events::dialog_options(g, out);
        let f = Self::f(g);
        if f.screen_num != 0 {
            return;
        }
        for (k, c) in [&f.choice1, &f.choice2].into_iter().enumerate() {
            if let Some(o) = out.get_mut(k) {
                o.names = c.id().map(Named::Relic);
            }
        }
    }

    /// `buttonEffect(buttonPressed)` (:51-107) on the class's `screenNum`. The body texts and
    /// the metrics are display and metrics.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                match button_pressed {
                    0 | 1 => trade(g, button_pressed == 0),
                    // :88-101 leave, and any other button.
                    _ => {}
                }
                Self::f_mut(g).screen_num = 1;
                let e = ev_mut(g);
                e.dialog.update_option(0, 2, &[], false);
                e.dialog.clear_remaining_options();
            }
            _ => events::open_map(g),
        }
    }
}

/// The constructor's buttons (:38-40): trade the first choice (OPTIONS 0, its name and a N'loth's
/// Gift preview), the second (OPTIONS 0 too), leave (2). [`Nloth::construct`]'s and
/// [`Nloth::relabel`]'s.
fn first_page(g: &mut Game) {
    let e = ev_mut(g);
    e.dialog.add_option(0, &[], false);
    e.dialog.add_option(0, &[], false);
    e.dialog.add_option(2, &[], false);
}

/// The relic at `i` of `player.relics` as Java's reference: its id and which copy of that id it
/// is.
fn held(g: &Game, i: usize) -> EventRelic {
    let id = g.player.relics[i].id;
    let copy = g.player.relics[..i].iter().filter(|r| r.id == id).count();
    EventRelic::Held {
        id,
        copy: copy as u8,
    }
}

/// :53-84 the trade of `choice1` (`first`) or `choice2`: with N'loth's Gift held, `gift = new
/// Circlet()` and nothing is lost; else `loseRelic(choice.relicId)` (the last held copy of the id
/// goes, every copy's `onUnequip` first); then `spawnRelicAndObtain(gift)`.
fn trade(g: &mut Game, first: bool) {
    if abstract_player::has_relic(g, RelicId::NlothsGift) {
        Nloth::f_mut(g).gift = EventRelic::Object(Box::new(Relic::make_copy(RelicId::Circlet)));
    } else {
        let f = Nloth::f(g);
        let choice = if first { &f.choice1 } else { &f.choice2 };
        let id = choice.id().expect("the constructor set both choices");
        let copies = g.player.relics.iter().filter(|r| r.id == id).count();
        // The copy `loseRelic` removes is the last one, and the card it holds outside the deck.
        let lost_held = g
            .player
            .relics
            .iter()
            .rposition(|r| r.id == id)
            .and_then(|last| relics::deck_card(g, last).held());
        if let Some(lost) = abstract_player::lose_relic_taking(g, id) {
            // The field that named the last copy now holds the lost object, and with it the card
            // it holds outside the deck (see `held_cards`). When no field names the last copy (a
            // choice naming an earlier copy was traded), nothing in Java reaches the lost object.
            let f = Nloth::f_mut(g);
            for c in [&mut f.choice1, &mut f.choice2] {
                if *c
                    == (EventRelic::Held {
                        id,
                        copy: (copies - 1) as u8,
                    })
                {
                    *c = EventRelic::Object(Box::new(lost.clone()));
                    f.lost_card = lost_held;
                }
            }
        }
    }
    let gift = std::mem::take(&mut Nloth::f_mut(g).gift);
    let EventRelic::Object(r) = gift else {
        unreachable!("the gift is a new object until it is obtained")
    };
    let id = r.id;
    // A duplicate Circlet is not added: the held one's counter goes up and the new object stays
    // the event's (`spawnRelicAndObtain`, J:rooms/AbstractRoom.java:198-212).
    let dropped = id == RelicId::Circlet && abstract_player::has_relic(g, RelicId::Circlet);
    let kept = if dropped { Some((*r).clone()) } else { None };
    abstract_room::spawn_relic_and_obtain(g, *r);
    Nloth::f_mut(g).gift = match kept {
        Some(r) => EventRelic::Object(Box::new(r)),
        None => EventRelic::Held {
            id,
            copy: (g.player.relics.iter().filter(|x| x.id == id).count() - 1) as u8,
        },
    };
}
