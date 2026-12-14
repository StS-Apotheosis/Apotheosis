//! Java: com/megacrit/cardcrawl/actions/unique/SpotWeaknessAction.java   [CALLS(single)]
//!
//! Java constructs `new StrengthPower(player, damageIncrease)` in `update()`; the card passes
//! that constructor in ([`PowerCtor`]: core code may not name a power class).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::monsters::MonRef;
use crate::powers::PowerCtor;

#[derive(Clone, Debug, PartialEq)]
pub struct SpotWeaknessAction {
    pub base: ActionBase,
    pub damage_increase: i32,
    pub target_monster: Option<MonRef>,
    /// `new StrengthPower(owner, amount)` (not a Java field).
    pub new_strength: PowerCtor,
}

impl SpotWeaknessAction {
    /// `new SpotWeaknessAction(damageIncrease, m)` (:18-23); `new_strength` is
    /// StrengthPower's constructor.
    pub fn new(damage_increase: i32, m: Option<MonRef>, new_strength: PowerCtor) -> Self {
        let base = ActionBase {
            duration: 0.0,
            action_type: Some(ActionType::Wait),
            ..ActionBase::default()
        };
        SpotWeaknessAction {
            base,
            damage_increase,
            target_monster: m,
            new_strength,
        }
    }
}

impl ActionClass for SpotWeaknessAction {
    const CLASS: &'static str = "actions.unique.SpotWeaknessAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("damageIncrease", FieldType::Int),
        FieldDecl::new("targetMonster", FieldType::Creature),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-38): Strength when the monster's intent has a damage number
    /// (`getIntentBaseDmg() >= 0`, J:monsters/AbstractMonster.java:1335-1337), whatever its
    /// state now.
    fn update(&mut self, g: &mut Game) {
        // Not Java (`crate::world`): the intent read below, when a world may have sampled it.
        // Its result is on the screen either way (the Strength, or the thought bubble), so
        // under Runic Dome the player learns whether the move has a damage number
        // (`crate::move_dist::learned`).
        if let Some(m) = self.target_monster {
            crate::world::mark_move_read(g, m);
            let attacks = g.mons.get(m).intent_base_dmg >= 0;
            crate::move_dist::learned(g, m, attacks, |mv| mv.base_damage >= 0);
        }
        if let Some(m) = self.target_monster
            && g.mons.get(m).intent_base_dmg >= 0
        {
            let p = Creature::Player;
            let pw = self.new_strength.call(p, self.damage_increase);
            let a = ApplyPowerAction::new(g, Some(p), Some(p), pw, self.damage_increase);
            add_to_bottom(g, Action::ApplyPower(a));
        } else {
            // ThoughtBubble(TEXT[0]): cosmetic
        }
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Int(self.damage_increase as i64),
            cx.creature(self.target_monster.map(Creature::Monster)),
        ]
    }
}
