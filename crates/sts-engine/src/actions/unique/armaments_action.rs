//! Java: com/megacrit/cardcrawl/actions/unique/ArmamentsAction.java   [CALLS(suspend)]
//!
//! The pattern of every action that opens a select screen (DESIGN §4.6): the first call may open
//! the hand select and stay current; the block that reads the selection sits outside the
//! first-call guard and runs on the first call after the screen closes.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{CardRef, HeldCards, abstract_card, card_group};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::screens::hand_card_select_screen;

#[derive(Clone, Debug, PartialEq)]
pub struct ArmamentsAction {
    pub base: ActionBase,
    /// `p`: `AbstractDungeon.player`.
    pub p: Creature,
    /// `cannotUpgrade`: the hand cards set aside while the screen is up.
    pub cannot_upgrade: HeldCards,
    pub upgraded: bool,
}

impl ArmamentsAction {
    /// `new ArmamentsAction(armamentsPlus)` (:19-24). `setValues` is never called: `amount` 0,
    /// `target`/`source` null, `startDuration` 0.
    pub fn new(armaments_plus: bool) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::CardManipulation),
            duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        };
        ArmamentsAction {
            base,
            p: Creature::Player,
            cannot_upgrade: HeldCards::new(),
            upgraded: armaments_plus,
        }
    }

    /// `returnCards()` (:97-103).
    fn return_cards(&self, g: &mut Game) {
        for &c in &self.cannot_upgrade {
            g.player.hand.push(c);
        }
        card_group::refresh_hand_layout(g);
    }
}

/// `c.upgrade(); c.superFlash(); c.applyPowers();` (superFlash is display).
fn upgrade_and_apply(g: &mut Game, c: CardRef) {
    if !abstract_card::upgrade_in(g, abstract_card::CardAt::Arena(c)) {
        // Not Java: the gate stopped the episode (an unported class): run nothing of it.
        return;
    }
    abstract_card::apply_powers(g, c);
}

impl ActionClass for ArmamentsAction {
    const CLASS: &'static str = "actions.unique.ArmamentsAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("cannotUpgrade", FieldType::Cards),
        FieldDecl::new("upgraded", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:26-95).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            if self.upgraded {
                // :30-36, a for-each over the hand
                let mut i = 0;
                while i < g.player.hand.len() {
                    let cme_len = g.player.hand.len();
                    let c = g.player.hand[i];
                    if abstract_card::can_upgrade(&g.cards[c]) {
                        upgrade_and_apply(g, c);
                    }
                    i += 1;
                    crate::cme_guard!(cme_len, g.player.hand.len(), i);
                }
                self.base.is_done = true;
                return;
            }
            // :42-46
            for i in 0..g.player.hand.len() {
                let c = g.player.hand[i];
                if !abstract_card::can_upgrade(&g.cards[c]) {
                    self.cannot_upgrade.push(c);
                }
            }
            if self.cannot_upgrade.len() == g.player.hand.len() {
                self.base.is_done = true;
                return;
            }
            // :53-63
            if g.player.hand.len() - self.cannot_upgrade.len() == 1 {
                let mut i = 0;
                while i < g.player.hand.len() {
                    let c = g.player.hand[i];
                    if abstract_card::can_upgrade(&g.cards[c]) {
                        upgrade_and_apply(g, c);
                        self.base.is_done = true;
                        return;
                    }
                    i += 1;
                }
            }
            // :65 hand.group.removeAll(cannotUpgrade): identity (AbstractCard has no equals)
            let cannot = &self.cannot_upgrade;
            g.player.hand.retain(|c| !cannot.contains(c));
            if g.player.hand.len() > 1 {
                hand_card_select_screen::open(g, 1, false, false, false, true, false);
                self.base.tick_duration();
                return;
            }
            if g.player.hand.len() == 1 {
                // :72-77 (unreachable: one upgradable card returned above)
                let c = *g.player.hand.last().expect("one card");
                abstract_card::upgrade_in(g, abstract_card::CardAt::Arena(c));
                self.return_cards(g);
                self.base.is_done = true;
            }
        }
        if !g.ui.hand_select.were_cards_retrieved {
            // :80-92, a for-each over selectedCards (its body changes only the hand)
            let mut i = 0;
            while i < g.ui.hand_select.selected.len() {
                let c = g.ui.hand_select.selected[i];
                upgrade_and_apply(g, c);
                g.player.hand.push(c);
                i += 1;
            }
            self.return_cards(g);
            g.ui.hand_select.were_cards_retrieved = true;
            g.ui.hand_select.selected.clear();
            self.base.is_done = true;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(Some(self.p)),
            cx.cards(&self.cannot_upgrade),
            Value::Bool(self.upgraded),
        ]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        for &c in &self.cannot_upgrade {
            v(c);
        }
    }
}
