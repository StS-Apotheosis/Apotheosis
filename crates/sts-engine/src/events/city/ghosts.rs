//! Java: com/megacrit/cardcrawl/events/city/Ghosts.java — become a ghost for half the max HP
//! (rounded up, at most max HP − 1): five Apparitions (three at A15+); or refuse.

use crate::creature::{self, Creature};
use crate::events::{self, EventClass, EventData, EventType, Relabelled, ev_mut};
use crate::game::Game;
use crate::generated::ids::{CardId, EventId};
use crate::num::jceil;

/// `Ghosts` (`Ghosts`).
pub struct Ghosts;

/// The generated id the class registers under (`EventId::Ghosts`).
pub const ID: EventId = EventId::Ghosts;

crate::java_fields! {
    /// J:events/city/Ghosts.java:25-26: the class's own `screenNum`, and `hpLoss`.
    pub struct Fields {
        screen_num: i32 = "screenNum",
        hp_loss: i32 = "hpLoss",
    }
}

impl EventClass for Ghosts {
    const PORTED: bool = true;
    const TYPE: EventType = EventType::Image;
    type Fields = Fields;

    fn new_data() -> EventData {
        EventData::Ghosts(Fields {
            screen_num: 0,
            hp_loss: 0,
        })
    }

    /// `Ghosts()` (:28-43): `hpLoss = MathUtils.ceil(maxHealth * 0.5F)` (javap: i2f, fmul,
    /// MathUtils.ceil), `maxHealth − 1` when it reaches the max HP; accept with the loss (OPTIONS
    /// 3 at A15+, whose text names three Apparitions; 0 below), refuse (2). The body and the
    /// Apparition preview are display.
    fn construct(g: &mut Game) {
        let max_hp = g.player.c.max_hp;
        let mut hp_loss = jceil(max_hp as f32 * 0.5);
        if hp_loss >= max_hp {
            hp_loss = max_hp.wrapping_sub(1);
        }
        Self::f_mut(g).hp_loss = hp_loss;
        first_page(g);
    }

    /// Not Java (the state reader; [`EventClass::relabel`]): the constructor's page (the class's
    /// `screenNum` 0), through the constructor's own builder ([`first_page`]: the ascension and the
    /// field `hpLoss`, the max HP's at the build). The pages after a choice have one button.
    const RELABEL: bool = true;

    fn relabel(g: &mut Game) -> Result<Relabelled, &'static str> {
        match Self::f(g).screen_num {
            0 => first_page(g),
            1 | 2 => ev_mut(g).dialog.add_option(5, &[], false),
            _ => return Err("unknown event page"),
        }
        Ok(Relabelled::Exact)
    }

    // `onEnterRoom()` (:46-50): a sound.

    /// `buttonEffect(buttonPressed)` (:53-79) on the class's `screenNum`.
    fn button_effect(g: &mut Game, button_pressed: i32) {
        match Self::f(g).screen_num {
            0 => {
                match button_pressed {
                    0 => {
                        let loss = Self::f(g).hp_loss;
                        creature::decrease_max_health(g, Creature::Player, loss);
                        become_ghost(g);
                        Self::f_mut(g).screen_num = 1;
                    }
                    _ => {
                        // logMetricIgnored: metrics
                        Self::f_mut(g).screen_num = 2;
                    }
                }
                let e = ev_mut(g);
                e.dialog.update_option(0, 5, &[], false);
                e.dialog.clear_remaining_options();
            }
            _ => events::open_map(g),
        }
    }
}

/// `becomeGhost()` (:81-95): five `new Apparition()` (id `Ghostly`; two fewer at A15+), each obtained through a
/// `ShowCardAndObtainEffect` on `effectList` (the id list is metrics).
fn become_ghost(g: &mut Game) {
    let mut amount = 5;
    if g.ascension_level >= 15 {
        amount -= 2;
    }
    for _ in 0..amount {
        let c = events::new_card(g, CardId::Ghostly);
        events::obtain_in_effect_list(g, c);
    }
}

/// The constructor's buttons (`Ghosts()`, :35-42), from the ascension and the field `hpLoss`:
/// accept with the loss (OPTIONS 3 at A15+, 0 below), refuse (2). [`Ghosts::construct`]'s and
/// [`Ghosts::relabel`]'s.
fn first_page(g: &mut Game) {
    let hp_loss = Ghosts::f(g).hp_loss;
    let label = if g.ascension_level >= 15 { 3 } else { 0 };
    let d = &mut ev_mut(g).dialog;
    d.add_option(label, &[hp_loss], false);
    d.add_option(2, &[], false);
}
