//! Java: com/megacrit/cardcrawl/actions/defect/RedoAction.java   [CALLS(single)]

use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::defect::evoke_orb_action::EvokeOrbAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::game::Game;
use crate::orbs::Orb;

/// `RedoAction` (a leaf action: `Action::Redo`).
#[derive(Clone, Debug, PartialEq)]
pub struct RedoAction {
    pub base: ActionBase,
    /// `AbstractOrb orb` (:9).
    pub orb: Option<Orb>,
}

impl RedoAction {
    /// `new RedoAction()` (:11-13).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        RedoAction {
            base: ActionBase {
                action_type: Some(ActionType::Damage),
                ..ActionBase::default()
            },
            orb: None,
        }
    }
}

impl LeafActionClass for RedoAction {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
}

impl ActionClass for RedoAction {
    const CLASS: &'static str = "actions.defect.RedoAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 72 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("orb", FieldType::Orb)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:16-28).
    fn update(&mut self, g: &mut Game) {
        if !g.player.orbs.is_empty() {
            // `this.orb = player.orbs.get(0)`: the orb by value where Java holds the object.
            // The EvokeOrbAction queued above the ChannelAction takes this orb out of its slot
            // before anything can change it (`onEvoke` only queues), so the copy the
            // ChannelAction holds is the object it channels again: a Dark keeps the evoke
            // amount it has gathered.
            let orb = g.player.orbs.as_slice()[0];
            self.orb = Some(orb);
            if orb.is_empty_slot() {
                self.base.is_done = true;
            } else {
                add_to_top(g, Action::Channel(ChannelAction::new_2(orb, false)));
                add_to_top(g, Action::EvokeOrb(EvokeOrbAction::new(1)));
            }
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::opt(self.orb.as_ref(), |o| cx.orb(o))]
    }
}
