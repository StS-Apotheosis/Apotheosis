//! Java: com/megacrit/cardcrawl/actions/defect/EssenceOfDarknessAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::fields::FieldDecl;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::OrbId;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::orbs;

/// `EssenceOfDarknessAction` (a leaf action: `Action::EssenceOfDarkness`).
#[derive(Clone, Debug, PartialEq)]
pub struct EssenceOfDarknessAction {
    pub base: ActionBase,
}

impl EssenceOfDarknessAction {
    /// `new EssenceOfDarknessAction(potency)` (:9-12). The constructor never sets `actionType`
    /// (it stays null).
    pub fn new(potency: i32) -> Self {
        EssenceOfDarknessAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                amount: potency,
                ..ActionBase::default()
            },
        }
    }
}

impl LeafActionClass for EssenceOfDarknessAction {
    /// Everything it creates (the Dark orb, through `channelOrb`) is ported.
    const PORTED: bool = true;
}

impl ActionClass for EssenceOfDarknessAction {
    const CLASS: &'static str = "actions.defect.EssenceOfDarknessAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 149 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:15-30): `amount` Dark orbs per orb slot (`player.orbs.size()`, read at
    /// each pass of the outer loop; `channelOrb` never changes it), each a `new Dark()` made
    /// where it is channelled. With no slot the loops run nothing.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            let mut i = 0;
            while i < g.player.orbs.as_slice().len() {
                let mut j = 0;
                while j < self.base.amount {
                    let orb = orbs::new(g, OrbId::Dark);
                    abstract_player::channel_orb(g, orb);
                    j += 1;
                }
                i += 1;
            }
            // :23-26 `if (Settings.FAST_MODE) { isDone = true; return; }`: the engine runs the
            // pinned FAST_MODE composition (DESIGN §0 item 3), so the first call is the last.
            self.base.is_done = true;
            return;
        }
        self.base.tick_duration();
    }
}
