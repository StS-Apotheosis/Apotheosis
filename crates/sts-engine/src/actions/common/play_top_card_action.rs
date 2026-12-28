//! Java: com/megacrit/cardcrawl/actions/common/PlayTopCardAction.java   [CALLS(single)]
//!
//! Havoc's path: the top card of the draw pile goes to limbo, then through the card queue as an
//! autoplay card (`NewQueueCardAction`); `UnlimboAction` takes it out of limbo first, so while it
//! waits in the queue it is in no pile.

use crate::actions::common::empty_deck_shuffle_action::EmptyDeckShuffleAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::new_queue_card_action::NewQueueCardAction;
use crate::actions::utility::unlimbo_action::UnlimboAction;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{abstract_card, card_group};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::know::HiddenTarget;
use crate::monsters::monster_group;

#[derive(Clone, Debug, PartialEq)]
pub struct PlayTopCardAction {
    pub base: ActionBase,
    pub exhaust_cards: bool,
    /// Not Java, not canonical state: the base `target` is a random one the player has not seen
    /// ([`HiddenTarget`]).
    pub rolled: HiddenTarget,
}

impl PlayTopCardAction {
    /// `new PlayTopCardAction(target, exhausts)` (:15-21).
    pub fn new(target: Option<Creature>, exhausts: bool) -> Self {
        PlayTopCardAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                action_type: Some(ActionType::Wait),
                source: Some(Creature::Player),
                target,
                ..ActionBase::default()
            },
            exhaust_cards: exhausts,
            rolled: HiddenTarget::NONE,
        }
    }

    /// `new PlayTopCardAction(getCurrRoom().monsters.getRandomMonster(null, true, cardRandomRng),
    /// exhausts)`: what each of the action's three creators writes (Distilled Chaos, Mayhem,
    /// Havoc). The target is drawn now, on `cardRandomRng` (null when every monster is basically
    /// dead), and stays hidden until the card is played ([`HiddenTarget`]).
    pub fn at_random_monster(g: &mut Game, exhausts: bool) -> Self {
        let rolled = HiddenTarget::of_roll_now(g); // not Java: crate::know
        let m = monster_group::get_random_monster_card_random(g, None, true);
        let mut a = PlayTopCardAction::new(m.map(Creature::Monster), exhausts);
        a.rolled = rolled;
        a
    }
}

impl ActionClass for PlayTopCardAction {
    const CLASS: &'static str = "actions.common.PlayTopCardAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("exhaustCards", FieldType::Bool)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:23-63).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            if g.player.draw.len() + g.player.discard.len() == 0 {
                self.base.is_done = true;
                return;
            }
            if g.player.draw.is_empty() {
                let mut again = PlayTopCardAction::new(self.base.target, self.exhaust_cards);
                again.rolled = self.rolled; // not Java: crate::know
                add_to_top(g, Action::PlayTopCard(again));
                let shuffle = EmptyDeckShuffleAction::new(g);
                add_to_top(g, Action::EmptyDeckShuffle(shuffle));
                self.base.is_done = true;
                return;
            }
            if !g.player.draw.is_empty() {
                // Not Java: the free-kill guard (`crate::free_kill`): a top card at a hidden
                // position is read.
                if g.fk.on {
                    crate::free_kill::note_top_card(g);
                }
                // drawPile.getTopCard() (J:cards/CardGroup.java:520-522)
                let card = *g.player.draw.last().expect("checked non-empty");
                card_group::remove_card(&mut g.player.draw, card);
                g.know.draw.pop_top(); // not Java: crate::know
                // getCurrRoom().souls.remove(card) (J:cards/SoulGroup.java:179-190): a soul keeps
                // its `card` after it arrives (J:cards/Soul.java:63-67), so this can drop an idle
                // soul from Java's reuse pool. Nothing to do here: under R-SOUL the card's
                // arrival has already happened, and the pool's size is not game state (the
                // engine does not model it).
                g.cards[card].exhaust_on_use_once = self.exhaust_cards;
                g.player.limbo.push(card);
                g.tally.autoplays += 1; // not Java: game::Tally
                // current_y, target_x/y, targetAngle, lighten, drawScale: layout and tint
                abstract_card::apply_powers(g, card);
                let mut q = NewQueueCardAction::new(card, self.base.target, false, true);
                q.rolled = self.rolled; // not Java: crate::know
                add_to_top(g, Action::NewQueueCard(q));
                add_to_top(g, Action::Unlimbo(UnlimboAction::new(card, false)));
                // FAST_MODE: WaitAction(ACTION_DUR_FASTER)
                add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
            }
            self.base.is_done = true;
        }
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Bool(self.exhaust_cards)]
    }
}
