//! Java: com/megacrit/cardcrawl/actions/common/SetMoveAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::monsters::{MonRef, abstract_monster};

/// `SetMoveAction`. Every constructor ends in the seven-argument one (:15-25), which sets only
/// the private fields: the base fields keep their initialisers (`actionType` null, duration 0).
/// `theNextName` is the move's display name (localised text), read only by `setMove`'s
/// `moveName` (itself display text); it is not kept (`UNDECLARED_ALLOWED` in the oracle gate).
#[derive(Clone, Debug, PartialEq)]
pub struct SetMoveAction {
    pub base: ActionBase,
    pub monster: MonRef,
    pub the_next_move: i8,
    pub the_next_intent: Intent,
    pub the_next_damage: i32,
    pub the_multiplier: i32,
    pub is_multiplier: bool,
}

impl SetMoveAction {
    /// `new SetMoveAction(monster, moveName, nextMove, intent, baseDamage, multiplierAmt,
    /// multiplier)` (:15-25) and its six-argument form without a name (:27-29).
    pub fn new_multi(
        monster: MonRef,
        next_move: i8,
        intent: Intent,
        base_damage: i32,
        multiplier_amt: i32,
        multiplier: bool,
    ) -> Self {
        SetMoveAction {
            base: ActionBase::default(),
            monster,
            the_next_move: next_move,
            the_next_intent: intent,
            the_next_damage: base_damage,
            the_multiplier: multiplier_amt,
            is_multiplier: multiplier,
        }
    }

    /// `new SetMoveAction(monster, [moveName,] nextMove, intent, baseDamage)` (:31-33, :39-41):
    /// no multiplier.
    pub fn new_dmg(monster: MonRef, next_move: i8, intent: Intent, base_damage: i32) -> Self {
        Self::new_multi(monster, next_move, intent, base_damage, 0, false)
    }

    /// `new SetMoveAction(monster, [moveName,] nextMove, intent)` (:35-37, :43-45): base damage
    /// -1.
    pub fn new(monster: MonRef, next_move: i8, intent: Intent) -> Self {
        Self::new_dmg(monster, next_move, intent, -1)
    }
}

impl ActionClass for SetMoveAction {
    const CLASS: &'static str = "actions.common.SetMoveAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("monster", FieldType::Creature),
        FieldDecl::new("theNextMove", FieldType::Int),
        FieldDecl::new("theNextIntent", FieldType::Enum),
        FieldDecl::new("theNextDamage", FieldType::Int),
        FieldDecl::new("theMultiplier", FieldType::Int),
        FieldDecl::new("isMultiplier", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:47-51): the six-argument `setMove`, then done.
    fn update(&mut self, g: &mut Game) {
        abstract_monster::set_move(
            g,
            self.monster,
            self.the_next_move,
            self.the_next_intent,
            self.the_next_damage,
            self.the_multiplier,
            self.is_multiplier,
        );
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(Some(Creature::Monster(self.monster))),
            Value::Int(i64::from(self.the_next_move)),
            Value::str(self.the_next_intent.java_name()),
            Value::Int(i64::from(self.the_next_damage)),
            Value::Int(i64::from(self.the_multiplier)),
            Value::Bool(self.is_multiplier),
        ]
    }
}
