//! Java: com/megacrit/cardcrawl/actions/defect/ChannelAction.java   [CALLS(single)]
//!
//! Channels its orb: `player.channelOrb(orbType)`, or, built with `autoEvoke = false`
//! (`RedoAction`), only when a slot is empty. A core action: `channelOrb` itself queues one when
//! every slot is full (J:characters/AbstractPlayer.java:2624).
//!
//! **The orb is held by value** where Java holds a reference (S5's `Orb`). The copy is the
//! object for as long as nothing else can reach the object, which is every Java caller's case
//! when the action runs: a card's or a power's `new ChannelAction(new X())` and `channelOrb`'s
//! own full-row `new ChannelAction(orbToSet)` hold an orb that is in no slot, so no Focus
//! refresh reaches it (`onModifyPower` walks `player.orbs` alone) until `channelOrb` applies
//! Focus; `RedoAction` holds the orb of slot 0, and the `EvokeOrbAction` it queues above this
//! action takes that orb out of the slots before anything can change it (`onEvoke` of each of
//! the four classes only queues). A leaf that queued a `ChannelAction` for an orb that stays
//! in a slot while the action waits would have to keep the copy current itself.

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::orbs::Orb;

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelAction {
    pub base: ActionBase,
    /// `AbstractOrb orbType` (:10): the orb to channel, by value (module docs).
    pub orb_type: Orb,
    /// `boolean autoEvoke` (:11).
    pub auto_evoke: bool,
}

impl ChannelAction {
    /// `new ChannelAction(newOrbType)` (:13-15): `this(newOrbType, true)`.
    pub fn new(new_orb_type: Orb) -> Self {
        Self::new_2(new_orb_type, true)
    }

    /// `new ChannelAction(newOrbType, autoEvoke)` (:17-21). The constructor never sets
    /// `actionType` (it stays null).
    pub fn new_2(new_orb_type: Orb, auto_evoke: bool) -> Self {
        ChannelAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            orb_type: new_orb_type,
            auto_evoke,
        }
    }
}

impl ActionClass for ChannelAction {
    const CLASS: &'static str = "actions.defect.ChannelAction";
    /// The jar's census (tools/scaffold/calls.json): `single`, measured on 2,112 instances,
    /// under FAST_MODE only (:37-40; with it off the action ticks its duration out).
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("orbType", FieldType::Orb),
        FieldDecl::new("autoEvoke", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:24-44).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            if self.auto_evoke {
                abstract_player::channel_orb(g, self.orb_type);
            } else {
                // :29-34 an enhanced-for over `player.orbs` that breaks at the first
                // `EmptyOrbSlot`, after `channelOrb`.
                let has_empty = g.player.orbs.as_slice().iter().any(Orb::is_empty_slot);
                if has_empty {
                    abstract_player::channel_orb(g, self.orb_type);
                }
            }
            // :37-40 `if (Settings.FAST_MODE) { isDone = true; return; }`: the engine runs
            // the pinned FAST_MODE composition (DESIGN §0 item 3), so the first call is the last.
            self.base.is_done = true;
            return;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.orb(&self.orb_type), Value::Bool(self.auto_evoke)]
    }
}
