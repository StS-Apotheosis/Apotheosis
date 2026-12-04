//! Java: com/megacrit/cardcrawl/relics/Pocketwatch.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::monsters::MonRef;
use crate::relics::{RelicClass, RelicData};

/// `Pocketwatch`.
pub struct Pocketwatch;

/// The generated id the class registers under (`RelicId::Pocketwatch`).
pub const ID: RelicId = RelicId::Pocketwatch;

crate::java_fields! {
    /// J:relics/Pocketwatch.java:11
    pub struct Fields {
        first_turn: bool = "firstTurn",
    }
}

// `new Pocketwatch()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Pocketwatch {
    /// Ported in full (M2 R1b).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers: `firstTurn = true` (:11).
    fn new_data() -> RelicData {
        RelicData::Pocketwatch(Fields { first_turn: true })
    }

    /// `atBattleStart()` (:23-26).
    fn at_battle_start(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
        Self::f_mut(g, i).first_turn = true;
    }

    /// `atTurnStartPostDraw()` (:29-38): after a turn with at most 3 cards played (not the
    /// first), `DrawCardAction(p, 3)` at the bottom, after the turn's draw; then the count
    /// restarts. `beginLongPulse` is render state.
    fn at_turn_start_post_draw(g: &mut Game, i: usize) {
        if g.player.relics[i].counter <= 3 && !Self::f(g, i).first_turn {
            let a = DrawCardAction::new(g, Some(Creature::Player), 3, false);
            add_to_bottom(g, Action::DrawCard(a));
        } else {
            Self::f_mut(g, i).first_turn = false;
        }
        g.player.relics[i].counter = 0;
    }

    /// `onPlayCard(card, m)` (:41-46): counts every card played (`counter++`, Java int
    /// arithmetic); `stopPulse` is render state.
    fn on_play_card(g: &mut Game, i: usize, _card: CardRef, _m: Option<MonRef>) {
        let r = &mut g.player.relics[i];
        r.counter = r.counter.wrapping_add(1);
    }

    /// `onVictory()` (:49-52): `stopPulse` is render state.
    fn on_victory(g: &mut Game, i: usize) {
        g.player.relics[i].counter = -1;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:55-57): the constructor (`new`)
}
