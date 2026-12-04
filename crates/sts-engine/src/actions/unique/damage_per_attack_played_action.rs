//! Java: com/megacrit/cardcrawl/actions/unique/DamagePerAttackPlayedAction.java   [CALLS(single)]

use crate::actions::common::attack_damage_random_enemy_action::AttackEffect;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;

/// `DamagePerAttackPlayedAction` (a leaf action: `Action::DamagePerAttackPlayed`).
#[derive(Clone, Debug, PartialEq)]
pub struct DamagePerAttackPlayedAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:11).
    pub info: DamageInfo,
}

impl DamagePerAttackPlayedAction {
    /// `new DamagePerAttackPlayedAction(target, info, effect)` (:13-18).
    /// `attackEffect` is cosmetic (the hits' animation).
    pub fn new(target: Option<Creature>, info: DamageInfo, _effect: AttackEffect) -> Self {
        let mut base = ActionBase::default();
        base.set_values_info(target, &info);
        base.action_type = Some(ActionType::Damage);
        DamagePerAttackPlayedAction { base, info }
    }

    /// `new DamagePerAttackPlayedAction(target, info)` (:20-22).
    pub fn new_2(target: Option<Creature>, info: DamageInfo) -> Self {
        Self::new(target, info, AttackEffect::None)
    }
}

impl LeafActionClass for DamagePerAttackPlayedAction {
    const PORTED: bool = true;
}

impl ActionClass for DamagePerAttackPlayedAction {
    const CLASS: &'static str = "actions.unique.DamagePerAttackPlayedAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 38 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("info", FieldType::DamageInfo)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-42).
    /// One hit at the top for every attack played this turn but one (the card that queued
    /// this action is in `cardsPlayedThisTurn` already). Java hands the one `info` object to
    /// every DamageAction; each gets a copy here. They differ only where a hit writes the object
    /// (`AbstractMonster.damage` sets `output = 1` on a monster with IntangiblePlayer,
    /// J:monsters/AbstractMonster.java:615-617), which no monster of the game has.
    fn update(&mut self, g: &mut Game) {
        self.base.is_done = true;
        if let Some(t) = self.base.target
            && g.core(t).hp > 0
        {
            let mut count = 0;
            for &c in &g.am.cards_played_this_turn {
                if g.cards[c].card_type() == CardType::Attack {
                    count += 1;
                }
            }
            count -= 1;
            for _ in 0..count {
                // attackEffect: cosmetic
                let a = DamageAction::new(g, Some(t), DamageInfoRef::Owned(self.info));
                add_to_top(g, Action::Damage(a));
            }
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.damage_info(&self.info)]
    }
}
