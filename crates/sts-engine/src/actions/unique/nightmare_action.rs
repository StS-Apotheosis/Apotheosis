//! Java: com/megacrit/cardcrawl/actions/unique/NightmareAction.java   [CALLS(suspend)]

use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::powers::nightmare_power;
use crate::screens::hand_card_select_screen;

/// `NightmareAction` (a leaf action: `Action::Nightmare`).
#[derive(Clone, Debug, PartialEq)]
pub struct NightmareAction {
    pub base: ActionBase,
    /// `AbstractPlayer p` (:17).
    pub p: Option<Creature>,
}

impl NightmareAction {
    /// `new NightmareAction(target, source, amount)` (:21-26).
    pub fn new(target: Option<Creature>, source: Option<Creature>, amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(target, source, amount);
        base.action_type = Some(ActionType::CardManipulation);
        base.duration = DURATION;
        NightmareAction { base, p: target }
    }
}

impl NightmareAction {
    /// `addToTop(new ApplyPowerAction(p, p, new NightmarePower(p, amount, c)))` (:36, :45).
    fn apply_nightmare(&self, g: &mut Game, c: CardRef) {
        let p = Some(Creature::Player);
        let pw = nightmare_power::new(g, Creature::Player, self.base.amount, c);
        let a = ApplyPowerAction::new(g, p, p, pw, self.base.amount);
        add_to_top(g, Action::ApplyPower(a));
    }
}

/// `DURATION = Settings.ACTION_DUR_XFAST` (:19).
const DURATION: f32 = ACTION_DUR_XFAST;

impl LeafActionClass for NightmareAction {
    /// Everything it creates (ApplyPowerAction, NightmarePower) is ported.
    const PORTED: bool = true;
}

impl ActionClass for NightmareAction {
    const CLASS: &'static str = "actions.unique.NightmareAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 57 instances.
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("p", FieldType::Creature)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:29-51).
    fn update(&mut self, g: &mut Game) {
        // `p` is the player (the card passes it as the target).
        if self.base.duration == DURATION {
            if g.player.hand.is_empty() {
                self.base.is_done = true;
            } else if g.player.hand.len() == 1 {
                let c = card_group::get_bottom_card(g, Pile::Hand);
                self.apply_nightmare(g, c);
                self.base.is_done = true;
            } else {
                hand_card_select_screen::open(g, 1, false, false, false, false, false);
                self.base.tick_duration();
            }
        } else {
            if !g.ui.hand_select.were_cards_retrieved {
                // selectedCards.getBottomCard()
                let tmp = g.ui.hand_select.selected[0];
                self.apply_nightmare(g, tmp);
                card_group::add_to_hand(g, tmp);
                g.ui.hand_select.selected.clear();
                g.ui.hand_select.were_cards_retrieved = true;
            }
            self.base.tick_duration();
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.creature(self.p)]
    }
}
