//! Java: com/megacrit/cardcrawl/actions/utility/NewQueueCardAction.java   [CALLS(single)]

use crate::actions::game_action_manager::add_card_queue_item;
use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::card_queue_item::CardQueueItem;
use crate::creature::Creature;
use crate::game::Game;
use crate::know::HiddenTarget;

#[derive(Clone, Debug, PartialEq)]
pub struct NewQueueCardAction {
    pub base: ActionBase,
    pub card: Option<CardRef>,
    pub random_target: bool,
    pub immediate_card: bool,
    pub autoplay_card: bool,
    /// Not Java, not canonical state: the base `target` is a random one the player has not seen
    /// ([`HiddenTarget`]; `PlayTopCardAction::rolled`).
    pub rolled: HiddenTarget,
}

impl NewQueueCardAction {
    /// `new NewQueueCardAction(card, target, immediateCard, autoplayCard)` (:21-27); it writes
    /// the base `target` only.
    pub fn new(
        card: CardRef,
        target: Option<Creature>,
        immediate_card: bool,
        autoplay_card: bool,
    ) -> Self {
        NewQueueCardAction {
            base: ActionBase {
                target,
                ..ActionBase::default()
            },
            card: Some(card),
            random_target: false,
            immediate_card,
            autoplay_card,
            rolled: HiddenTarget::NONE,
        }
    }

    /// `new NewQueueCardAction()` (:47-49) → `this(null, null)`: the end-of-turn marker queuer.
    pub fn end_turn() -> Self {
        NewQueueCardAction {
            base: ActionBase::default(),
            card: None,
            random_target: false,
            immediate_card: false,
            autoplay_card: false,
            rolled: HiddenTarget::NONE,
        }
    }
}

impl ActionClass for NewQueueCardAction {
    const CLASS: &'static str = "actions.utility.NewQueueCardAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("card", FieldType::Card),
        FieldDecl::new("randomTarget", FieldType::Bool),
        FieldDecl::new("immediateCard", FieldType::Bool),
        FieldDecl::new("autoplayCard", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:51-80).
    fn update(&mut self, g: &mut Game) {
        match self.card {
            None => {
                if !g.am.card_queue.iter().any(|i| i.card.is_none()) {
                    g.am.card_queue.push_back(CardQueueItem::end_turn_marker());
                }
            }
            Some(c) => {
                if !g.am.card_queue.iter().any(|i| i.card == Some(c)) {
                    let energy = g.player.energy;
                    if self.random_target {
                        let mut item =
                            CardQueueItem::new(c, None, energy, false, self.autoplay_card);
                        item.random_target = true;
                        add_card_queue_item(g, item, self.immediate_card);
                    } else {
                        let m = match self.base.target {
                            None => None,
                            Some(Creature::Monster(m)) => Some(m),
                            Some(Creature::Player) => {
                                // "does not contain an AbstractMonster" (logged)
                                self.base.is_done = true;
                                return;
                            }
                        };
                        let mut item = CardQueueItem::new(c, m, energy, false, self.autoplay_card);
                        item.rolled = self.rolled; // not Java: crate::know
                        add_card_queue_item(g, item, self.immediate_card);
                    }
                }
            }
        }
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.card_opt(self.card),
            Value::Bool(self.random_target),
            Value::Bool(self.immediate_card),
            Value::Bool(self.autoplay_card),
        ]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(c) = self.card {
            v(c);
        }
    }
}
