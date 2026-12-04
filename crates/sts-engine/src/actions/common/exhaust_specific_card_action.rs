//! Java: com/megacrit/cardcrawl/actions/common/ExhaustSpecificCardAction.java   [CALLS(first)]
//!
//! Its `group` is a `CardGroup` reference; every caller in scope passes `player.hand`
//! (the ethereal trigger, Clumsy, ExhaustAllEthereal, ExhaustAllNonAttack, BlockPerNonAttack), so
//! it is held as the pile it names and the dump shows that pile's current contents.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;

#[derive(Clone, Debug, PartialEq)]
pub struct ExhaustSpecificCardAction {
    pub base: ActionBase,
    pub target_card: CardRef,
    pub group: Pile,
    pub starting_duration: f32,
}

impl ExhaustSpecificCardAction {
    /// `new ExhaustSpecificCardAction(targetCard, group)` (:24-26) → the three-argument
    /// constructor with `isFast = false`, which it ignores (:15-22). `setValues(p, p, this.amount)`
    /// passes the still-zero `amount`.
    pub fn new(target_card: CardRef, group: Pile) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), Some(Creature::Player), 0);
        base.action_type = Some(ActionType::Exhaust);
        let starting_duration = ACTION_DUR_FAST;
        base.duration = starting_duration;
        ExhaustSpecificCardAction {
            base,
            target_card,
            group,
            starting_duration,
        }
    }
}

impl ActionClass for ExhaustSpecificCardAction {
    const CLASS: &'static str = "actions.common.ExhaustSpecificCardAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("targetCard", FieldType::Card),
        FieldDecl::new("group", FieldType::Cards),
        FieldDecl::new("startingDuration", FieldType::Float),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:28-38).
    fn update(&mut self, g: &mut Game) {
        let c = self.target_card;
        if self.base.duration == self.starting_duration
            && card_group::pile(g, self.group).contains(&c)
        {
            card_group::move_to_exhaust_pile(g, self.group, c);
            // CardCrawlGame.dungeon.checkForPactAchievement(): achievement, not modelled
            g.cards[c].exhaust_on_use_once = false;
            g.cards[c].free_to_play_once = false;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.card(self.target_card),
            cx.cards(card_group::pile(cx.g, self.group)),
            Value::f32(self.starting_duration),
        ]
    }

    fn visit_cards(&self, g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.target_card);
        for &c in card_group::pile(g, self.group) {
            v(c);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/ExhaustSpecificCardAction.java:28-38): the card is exhausted
    //! on the first call only when the group still holds it (a second action on the same card,
    //! as the ethereal trigger and ExhaustAllEtherealAction queue for Ghostly Armor, is inert),
    //! and the action takes three calls at `TICK` (0.25 - 3 TICK < 0).

    use super::*;
    use crate::actions::Action;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn exhausts_only_a_card_still_in_the_group() {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        let c = g.player.draw[0];
        g.player.draw.remove(0);
        g.player.hand.push(c);
        g.cards[c].free_to_play_once = true;
        g.cards[c].exhaust_on_use_once = true;
        let mut a = Action::ExhaustSpecificCard(ExhaustSpecificCardAction::new(c, Pile::Hand));
        let mut again = Action::ExhaustSpecificCard(ExhaustSpecificCardAction::new(c, Pile::Hand));
        a.update(&mut g);
        assert!(!g.player.hand.contains(&c));
        assert_eq!(g.player.exhaust.last(), Some(&c));
        assert!(!g.cards[c].free_to_play_once && !g.cards[c].exhaust_on_use_once);
        assert!(!a.is_done());
        a.update(&mut g);
        assert!(!a.is_done());
        a.update(&mut g);
        assert!(a.is_done());
        let exhausted = g.player.exhaust.len();
        g.cards[c].free_to_play_once = true;
        again.update(&mut g);
        assert_eq!(g.player.exhaust.len(), exhausted);
        assert!(
            g.cards[c].free_to_play_once,
            "not in the group: no field is reset"
        );
    }
}
