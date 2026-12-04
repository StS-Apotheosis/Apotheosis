//! Java: com/megacrit/cardcrawl/actions/watcher/ExpungeVFXAction.java   [CALLS(single)]

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::sfx_action::SfxAction;
use crate::actions::{Action, ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::creature::{self, Creature};
use crate::game::Game;

/// `ExpungeVFXAction` (a leaf action: `Action::ExpungeVFX`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExpungeVFXAction {
    pub base: ActionBase,
}

impl ExpungeVFXAction {
    /// `new ExpungeVFXAction(m)` (:12-14).
    pub fn new(m: Option<Creature>) -> Self {
        // `this.source = m`; no duration, no `actionType`: the base's defaults.
        ExpungeVFXAction {
            base: ActionBase {
                source: m,
                ..ActionBase::default()
            },
        }
    }
}

impl LeafActionClass for ExpungeVFXAction {
    /// Everything it creates (a VFXAction slot, two SFXActions) is ported.
    const PORTED: bool = true;
}

impl ActionClass for ExpungeVFXAction {
    const CLASS: &'static str = "actions.watcher.ExpungeVFXAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 29 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-31).
    fn update(&mut self, g: &mut Game) {
        let source = self.base.source.expect("Expunger targets an enemy");
        if !creature::is_dead_or_escaped(g, source) {
            // :19-27, each at the top: the slash's VFXAction, then the two sounds above it.
            add_to_top(g, Action::cosmetic(CosmeticClass::Vfx));
            add_to_top(g, Action::Sfx(SfxAction::new()));
            add_to_top(g, Action::Sfx(SfxAction::new()));
        }
        self.base.is_done = true;
    }
}
