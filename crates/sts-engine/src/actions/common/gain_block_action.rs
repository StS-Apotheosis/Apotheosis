//! Java: com/megacrit/cardcrawl/actions/common/GainBlockAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::cards::abstract_card;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_XFAST;

/// `DUR` = 0.25F (:11).
const DUR: f32 = 0.25;

#[derive(Clone, Debug, PartialEq)]
pub struct GainBlockAction {
    pub base: ActionBase,
}

impl GainBlockAction {
    /// `new GainBlockAction(target, amount)` (:13-19): no `setValues`, so `source` stays null.
    pub fn with_target(target: Option<Creature>, amount: i32) -> Self {
        let base = ActionBase {
            target,
            amount,
            action_type: Some(ActionType::Block),
            duration: DUR,
            start_duration: DUR,
            ..ActionBase::default()
        };
        GainBlockAction { base }
    }

    /// `new GainBlockAction(target, amount, superFast)` (:28-33).
    pub fn with_target_fast(target: Option<Creature>, amount: i32, super_fast: bool) -> Self {
        let mut a = Self::with_target(target, amount);
        if super_fast {
            a.base.start_duration = ACTION_DUR_XFAST;
            a.base.duration = a.base.start_duration;
        }
        a
    }

    /// `new GainBlockAction(target, source, amount)` (:21-26).
    pub fn new(target: Option<Creature>, source: Option<Creature>, amount: i32) -> Self {
        let mut base = ActionBase::default();
        base.set_values(target, source, amount);
        base.action_type = Some(ActionType::Block);
        base.duration = DUR;
        base.start_duration = DUR;
        GainBlockAction { base }
    }

    /// `new GainBlockAction(target, source, amount, superFast)` (:35-40): the three-argument
    /// form, then with `superFast` both durations are `ACTION_DUR_XFAST` (a Frost orb's passive,
    /// J:orbs/Frost.java:57).
    pub fn new_fast(
        target: Option<Creature>,
        source: Option<Creature>,
        amount: i32,
        super_fast: bool,
    ) -> Self {
        let mut a = Self::new(target, source, amount);
        if super_fast {
            a.base.start_duration = ACTION_DUR_XFAST;
            a.base.duration = a.base.start_duration;
        }
        a
    }
}

impl ActionClass for GainBlockAction {
    const CLASS: &'static str = "actions.common.GainBlockAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:42-54).
    fn update(&mut self, g: &mut Game) {
        let t = self
            .base
            .target
            .expect("GainBlockAction dereferences its target");
        if !g.core(t).is_dying
            && !g.core(t).is_dead
            && self.base.duration == self.base.start_duration
        {
            // FlashAtkImgEffect: cosmetic
            creature::add_block(g, t, self.base.amount);
            let mut i = 0;
            while i < g.player.hand.len() {
                let c = g.player.hand[i];
                abstract_card::apply_powers(g, c);
                i += 1;
            }
        }
        self.base.tick_duration();
    }
}
