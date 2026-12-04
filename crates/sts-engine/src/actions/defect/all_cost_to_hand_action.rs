//! Java: com/megacrit/cardcrawl/actions/defect/AllCostToHandAction.java   [CALLS(single)]

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::discard_to_hand_action::DiscardToHandAction;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;

/// `AllCostToHandAction` (a leaf action: `Action::AllCostToHand`).
#[derive(Clone, Debug, PartialEq)]
pub struct AllCostToHandAction {
    pub base: ActionBase,
    /// `AbstractPlayer p` (:10).
    pub p: Option<Creature>,
    /// `int costTarget` (:11).
    pub cost_target: i32,
}

impl AllCostToHandAction {
    /// `new AllCostToHandAction(costToTarget)` (:13-17).
    pub fn new(cost_to_target: i32) -> Self {
        // :10, the field initialiser: `p = AbstractDungeon.player`.
        let p = Some(Creature::Player);
        let mut base = ActionBase::default();
        // :14, `setValues(p, player, this.amount)`: `amount` still holds its initial 0.
        let amount = base.amount;
        base.set_values(p, Some(Creature::Player), amount);
        // :15
        base.action_type = Some(ActionType::CardManipulation);
        AllCostToHandAction {
            base,
            p,
            // :16
            cost_target: cost_to_target,
        }
    }
}

impl LeafActionClass for AllCostToHandAction {
    /// It creates DiscardToHandAction, which is ported.
    const PORTED: bool = true;
}

impl ActionClass for AllCostToHandAction {
    const CLASS: &'static str = "actions.defect.AllCostToHandAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 57 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("costTarget", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:20-31).
    fn update(&mut self, g: &mut Game) {
        // :21-27, `this.p` is the player. `addToBot` does not touch the discard pile, so the
        // loop walks the list as Java's iterator does.
        if !g.player.discard.is_empty() {
            let mut i = 0;
            while i < g.player.discard.len() {
                let card = g.player.discard[i];
                if g.cards[card].cost == self.cost_target || g.cards[card].free_to_play_once {
                    add_to_bottom(g, Action::DiscardToHand(DiscardToHandAction::new(card)));
                }
                i += 1;
            }
        }
        // :29-30
        self.base.tick_duration();
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(self.p), Value::int(self.cost_target)]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/defect/AllCostToHandAction.java:20-31): every discard-pile card whose
    //! `cost` is the target, or that is `freeToPlayOnce` (a branch the stress campaigns do not
    //! tell apart: a card played free resets the flag), gets its own DiscardToHandAction at the
    //! bottom, in the pile's order; an empty pile queues nothing. Done on the first call.

    use super::*;
    use crate::cards::CardRef;
    use crate::cards::abstract_card::make_copy;
    use crate::generated::ids::{CardId, EncounterId};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn queues_the_zero_cost_and_free_cards_in_pile_order() {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        g.player.discard.clear();
        let mut a = Action::AllCostToHand(AllCostToHandAction::new(0));
        a.update(&mut g);
        assert!(a.is_done() && g.am.actions.is_empty());

        // Anger costs 0, Strike_R and Bash do not; the second Strike_R is free once.
        let push = |g: &mut Game, id: CardId, free: bool| {
            let mut tmpl = make_copy(id, &mut g.ids);
            tmpl.free_to_play_once = free;
            let c = g.cards.push(tmpl);
            g.player.discard.push(c);
            c
        };
        let strike = push(&mut g, CardId::StrikeR, false);
        let anger = push(&mut g, CardId::Anger, false);
        let bash = push(&mut g, CardId::Bash, false);
        let free = push(&mut g, CardId::StrikeR, true);
        assert_eq!(g.cards[anger].cost, 0);
        assert!(g.cards[strike].cost != 0 && g.cards[bash].cost != 0);
        let mut a = Action::AllCostToHand(AllCostToHandAction::new(0));
        a.update(&mut g);
        assert!(a.is_done());
        let got: Vec<CardRef> =
            g.am.actions
                .iter()
                .map(|a| match a {
                    Action::DiscardToHand(d) => d.card.unwrap(),
                    other => panic!("{}", other.class()),
                })
                .collect();
        assert_eq!(got, vec![anger, free]);
        // The pile itself is untouched until the queued actions run.
        assert_eq!(g.player.discard, vec![strike, anger, bash, free]);
    }
}
