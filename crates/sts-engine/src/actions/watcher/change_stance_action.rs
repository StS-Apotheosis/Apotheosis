//! Java: com/megacrit/cardcrawl/actions/watcher/ChangeStanceAction.java   [CALLS(single)]
//!
//! The one place the player's stance changes in combat (the room change's reset to Neutral is
//! `abstract_dungeon::reset_player`). A core action: the three stances, 12 cards, three powers,
//! three leaf actions, a potion and a relic queue it, and `DivinityStance` itself. Core builds
//! the new stance by its id ([`stances::new`], `AbstractStance.getStanceFromName`) and never
//! names a stance class.
//!
//! **An unported stance stops the episode here** ([`stances::content_gate`], not Java): the
//! stance object is not built, no hook of the change runs (the powers', the relics', the old
//! stance's exit) and the action is done, so nothing ever stands in a stance whose class is a
//! stub, and the eight stance sites of the damage pipeline and the turn never dispatch to one.

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{CanonField, FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::characters::abstract_player::{self, PlayerStance};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::ids::StanceId;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::powers;
use crate::relics;
use crate::stances;

/// `player.hasPower("CannotChangeStancePower")` (:28-31). The power's class exists in the jar
/// (`powers.watcher.CannotChangeStancePower`), but nothing in the game constructs it (grep of
/// `game-src/`: the class's own file is the only `new CannotChangeStancePower`), so no player
/// ever holds it: the check is this constant, as the census's machinery item M2 records.
const HAS_CANNOT_CHANGE_STANCE_POWER: bool = false;

#[derive(Clone, Debug, PartialEq)]
pub struct ChangeStanceAction {
    pub base: ActionBase,
    /// `id` (:12): the new stance's `STANCE_ID`.
    pub id: StanceId,
    /// `newStance` (:13): null until the constructor that takes a stance object or the first
    /// `update()` sets it. A stance object is its class's id (`crate::stances`).
    pub new_stance: Option<StanceId>,
}

impl ChangeStanceAction {
    /// `new ChangeStanceAction(stanceId)` (:15-18): `ACTION_DUR_FAST`; no `setValues`, no
    /// `actionType`.
    pub fn new(stance_id: StanceId) -> Self {
        ChangeStanceAction {
            base: ActionBase {
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            id: stance_id,
            new_stance: None,
        }
    }

    /// `new ChangeStanceAction(newStance)` (:20-23): `this(newStance.ID)`, then the object kept.
    /// No class of the game calls it outside `actions/deprecated`; `new_stance` is what the
    /// caller built (`stances::new`).
    pub fn new_2(new_stance: StanceId) -> Self {
        let mut a = Self::new(new_stance);
        a.new_stance = Some(new_stance);
        a
    }
}

impl ActionClass for ChangeStanceAction {
    const CLASS: &'static str = "actions.watcher.ChangeStanceAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("id", FieldType::String),
        FieldDecl::new("newStance", FieldType::Stance),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-74). FAST_MODE is pinned on (O7), so the first call ends the action
    /// (:67-70) and the `tickDuration()` of :73 is never reached with the duration untouched.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            if HAS_CANNOT_CHANGE_STANCE_POWER {
                self.base.is_done = true;
                return;
            }
            // :33 `oldStance`: the object the player stands in, its class.
            let old_stance = g.player.stance.id();
            if old_stance != self.id {
                // Not Java: the content gate of the stance this action builds by id or was
                // handed. The caller returns before any hook of the change.
                if !stances::content_gate(g, self.id) {
                    self.base.is_done = true;
                    return;
                }
                if self.new_stance.is_none() {
                    self.new_stance = Some(stances::new(self.id));
                }
                let new_stance = self.new_stance.expect("set above");
                // :39-41, a for-each over `player.powers` (Mental Fortress and Rushdown queue).
                let mut i = 0;
                while i < g.player.c.powers.len() {
                    let cme_len = g.player.c.powers.len();
                    let p = g.player.c.powers[i];
                    powers::on_change_stance(g, p, old_stance, new_stance);
                    i += 1;
                    crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
                }
                // :43-45, a for-each over `player.relics` (Violet Lotus).
                let mut i = 0;
                while i < g.player.relics.len() {
                    let cme_len = g.player.relics.len();
                    relics::on_change_stance(g, i, old_stance, new_stance);
                    i += 1;
                    crate::cme_guard!(cme_len, g.player.relics.len(), i);
                }
                // :47-49
                stances::on_exit_stance(g, old_stance);
                g.player.stance = PlayerStance::of(new_stance);
                stances::on_enter_stance(g, new_stance);
                // :50-55 `uniqueStancesThisCombat`: the key's count plus one, or 1 for a new key
                // (a Java `int` sum).
                let n = &mut g.am.unique_stances_this_combat[new_stance.index()];
                *n = n.wrapping_add(1);
                // :57
                abstract_player::switched_stance(g);
                // :59-61, a for-each over the discard pile (Flurry of Blows queues its return).
                let mut i = 0;
                while i < g.player.discard.len() {
                    let cme_len = g.player.discard.len();
                    let c = g.player.discard[i];
                    abstract_card::trigger_exhausted_cards_on_stance_change(g, c, new_stance);
                    i += 1;
                    crate::cme_guard!(cme_len, g.player.discard.len(), i);
                }
                // :63 `player.onStanceChange(id)`: empty in `AbstractPlayer`
                // (J:characters/AbstractPlayer.java:2772-2773); the Watcher's override is its
                // eye animation (J:characters/Watcher.java).
            }
            // :66
            abstract_dungeon::on_modify_power(g);
            // :67-70 `Settings.FAST_MODE`
            self.base.is_done = true;
            return;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::str(self.id.java_id()), self.new_stance.canon(cx)]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/watcher/ChangeStanceAction.java): what the two constructors leave
    //! in the base fields and the declared ones.

    use super::*;

    #[test]
    fn the_constructors_set_the_duration_and_the_stance() {
        let a = ChangeStanceAction::new(StanceId::Wrath);
        // :16 the duration alone: no `setValues`, no action type, no amount.
        assert_eq!(a.base.duration, ACTION_DUR_FAST);
        assert_eq!(a.base.start_duration, 0.0);
        assert_eq!(a.base.action_type, None);
        assert_eq!(
            (a.base.amount, a.base.target, a.base.source),
            (0, None, None)
        );
        assert_eq!((a.id, a.new_stance), (StanceId::Wrath, None));
        // :21-22 `this(newStance.ID)`, then the object.
        let b = ChangeStanceAction::new_2(StanceId::Calm);
        assert_eq!(b.base, a.base);
        assert_eq!((b.id, b.new_stance), (StanceId::Calm, Some(StanceId::Calm)));
    }
}
