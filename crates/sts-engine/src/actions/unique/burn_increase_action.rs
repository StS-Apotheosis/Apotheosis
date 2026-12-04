//! Java: com/megacrit/cardcrawl/actions/unique/BurnIncreaseAction.java   [CALLS(multi)]
//!
//! Hexaghost's Inferno (J:monsters/exordium/Hexaghost.java:203): every Burn in the discard and
//! draw piles is upgraded on the first call, and about halfway through the 3 s duration three new
//! upgraded Burns go to the discard pile through `ShowCardAndAddToDiscardEffect`s. `upgrade()` is
//! called on the card directly, not gated on `canUpgrade()` (false for a status card).

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::vfx::{self, card_manip::show_card_and_add_to_discard_effect};

/// `DURATION` (:10), the constructor's duration and the first-call guard's literal 3.0F (:20).
const DURATION: f32 = 3.0;

#[derive(Clone, Debug, PartialEq)]
pub struct BurnIncreaseAction {
    pub base: ActionBase,
    pub got_burned: bool,
}

impl BurnIncreaseAction {
    /// `new BurnIncreaseAction()` (:13-16): duration 3.0, `actionType` WAIT; `setValues` is never
    /// called (`amount`, `target` and `source` keep their initialisers).
    pub fn new() -> Self {
        let base = ActionBase {
            duration: DURATION,
            action_type: Some(ActionType::Wait),
            ..ActionBase::default()
        };
        BurnIncreaseAction {
            base,
            got_burned: false,
        }
    }
}

impl Default for BurnIncreaseAction {
    fn default() -> Self {
        Self::new()
    }
}

/// `new Burn()` then `upgrade()` (:36-37, 39-40, 42-43): a new arena card.
fn new_burn_plus(g: &mut Game) -> crate::cards::CardRef {
    let mut b = abstract_card::make_copy(CardId::Burn, &mut g.ids);
    abstract_card::upgrade_in(g, abstract_card::CardAt::Value(&mut b));
    g.cards.push(b)
}

impl ActionClass for BurnIncreaseAction {
    const CLASS: &'static str = "actions.unique.BurnIncreaseAction";
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("gotBurned", FieldType::Bool)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:18-48). First call: `upgrade()` on each Burn (`instanceof Burn`) of the
    /// discard pile, then of the draw pile (for-each loops; `upgrade` changes no pile). Once
    /// `duration < 1.5F` (the first such call): three times a new Burn, upgraded, to the discard
    /// pile through a `ShowCardAndAddToDiscardEffect` (the one-argument form: the card goes in at
    /// once, the effect's completion is DEFERRED). Then `tickDuration()`.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == DURATION {
            for i in 0..g.player.discard.len() {
                let c = g.player.discard[i];
                if g.cards[c].id == CardId::Burn {
                    abstract_card::upgrade_in(g, abstract_card::CardAt::Arena(c));
                }
            }
            for i in 0..g.player.draw.len() {
                let c = g.player.draw[i];
                if g.cards[c].id == CardId::Burn {
                    abstract_card::upgrade_in(g, abstract_card::CardAt::Arena(c));
                }
            }
        }
        if self.base.duration < 1.5 && !self.got_burned {
            self.got_burned = true;
            for _ in 0..3 {
                let b = new_burn_plus(g);
                let e = show_card_and_add_to_discard_effect::new(g, b);
                vfx::add_to_effect_list(g, e);
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Bool(self.got_burned)]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/BurnIncreaseAction.java): the Burns in the discard and draw
    //! piles are upgraded on the first call only (a Burn added later stays as it is), the three
    //! new Burn+ arrive on the first call below 1.5F, and the action finishes once the duration
    //! is negative. Lockstep compares the piles only at the next decision.

    use super::*;
    use crate::actions::{Action, TICK};
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;
    use crate::vfx::Effect;

    fn burn(g: &mut Game) -> crate::cards::CardRef {
        let b = abstract_card::make_copy(CardId::Burn, &mut g.ids);
        g.cards.push(b)
    }

    #[test]
    fn upgrades_then_adds_three_burn_plus_then_finishes() {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        let in_discard = burn(&mut g);
        g.player.discard.push(in_discard);
        let in_draw = burn(&mut g);
        g.player.draw.push(in_draw);
        let in_hand = burn(&mut g);
        g.player.hand.push(in_hand);
        let discard_before = g.player.discard.len();
        let fx_before = g.fx.list.len();

        let a = BurnIncreaseAction::new();
        assert_eq!(a.base.action_type, Some(ActionType::Wait));
        assert_eq!(
            (a.base.amount, a.base.target, a.base.source),
            (0, None, None)
        );
        let mut a = Action::BurnIncrease(a);
        a.update(&mut g);
        for (c, up) in [(in_discard, true), (in_draw, true), (in_hand, false)] {
            assert_eq!(g.cards[c].upgraded, up);
            assert_eq!(g.cards[c].magic, if up { 4 } else { 2 });
        }
        // A Burn that arrives after the first call is not upgraded.
        let late = burn(&mut g);
        g.player.discard.push(late);
        let mut calls = 1;
        let mut d = DURATION - TICK;
        while d >= 1.5 {
            a.update(&mut g);
            calls += 1;
            d -= TICK;
            assert_eq!(g.fx.list.len(), fx_before);
        }
        // The first call that sees duration < 1.5: three Burn+ in the discard pile, one effect
        // each.
        a.update(&mut g);
        calls += 1;
        assert_eq!(g.fx.list.len(), fx_before + 3);
        assert_eq!(g.player.discard.len(), discard_before + 1 + 3);
        for e in &g.fx.list[fx_before..] {
            let Effect::ShowCardAndAddToDiscard { card } = e else {
                panic!("{e:?}")
            };
            let c = &g.cards[*card];
            assert_eq!((c.id, c.upgraded, c.magic), (CardId::Burn, true, 4));
            assert!(g.player.discard.contains(card));
        }
        assert!(!g.cards[late].upgraded);
        while !a.is_done() {
            a.update(&mut g);
            calls += 1;
        }
        assert_eq!(g.fx.list.len(), fx_before + 3, "only once");
        // tickDuration: done once 3.0F counted down by TICK is negative.
        let (mut d, mut want) = (DURATION, 0);
        while d >= 0.0 {
            d -= TICK;
            want += 1;
        }
        assert_eq!(calls, want);
    }
}
