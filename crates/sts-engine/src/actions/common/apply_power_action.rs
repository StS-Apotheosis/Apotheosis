//! Java: com/megacrit/cardcrawl/actions/common/ApplyPowerAction.java   [CALLS(first)]

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, TICK};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::abstract_card;
use crate::cards::card_group::{self, Pile};
use crate::characters::abstract_player::{get_relic, has_relic};
use crate::coverage::{self, Cov};
use crate::creature::{Creature, get_power, has_power, is_dead_or_escaped};
use crate::dungeons::abstract_dungeon::on_modify_power;
use crate::game::Game;
use crate::generated::enums::{CardType, PowerType};
use crate::generated::ids::{PowerId, RelicId};
use crate::monsters::monster_group;
use crate::powers::{self, Power, PowerData, PowerRef};
use crate::relics;
use crate::{cme_guard, cov};

/// Coverage (M1 plan §3): which debuff the Artifact branch negated.
#[cfg_attr(not(feature = "coverage"), allow(unused_variables))]
fn count_negated(g: &mut Game, id: PowerId) {
    match id {
        PowerId::Weakened => cov!(g, Cov::ArtifactNegatedWeak),
        PowerId::Vulnerable => cov!(g, Cov::ArtifactNegatedVuln),
        PowerId::Entangled => cov!(g, Cov::ArtifactNegatedEntangled),
        PowerId::Frail => cov!(g, Cov::ArtifactNegatedFrail),
        _ => {}
    }
}

/// `justApplied` of the powers that have one (Weak, Frail, Vulnerable).
fn just_applied(g: &Game, p: PowerRef) -> Option<bool> {
    match &g.powers[p].data {
        PowerData::Weakened(f) => Some(f.just_applied),
        PowerData::Frail(f) => Some(f.just_applied),
        PowerData::Vulnerable(f) => Some(f.just_applied),
        _ => None,
    }
}

/// Coverage (M1 plan §3) of the stack path, before `stackPower`: `existing` is the target's
/// power being stacked onto, `new` the power object the action would have added. A turn-based
/// debuff stacked while its `justApplied` is still set (a second application in the same monster
/// turn); or one whose `justApplied` was cleared, by an application that would have set it (a
/// monster's re-application after the grace round: stacking keeps the cleared flag). A second
/// Clockwork Souvenir is the only M1 way to stack Artifact.
fn count_stack(g: &mut Game, existing: PowerRef, new: PowerRef) {
    match (just_applied(g, existing), just_applied(g, new)) {
        (Some(true), _) => cov!(g, Cov::DebuffStackedWhileJustApplied),
        (Some(false), Some(true)) => cov!(g, Cov::DebuffStackedAfterClear),
        _ => {}
    }
    if g.powers[existing].id == PowerId::Artifact {
        cov!(g, Cov::ArtifactStackedBySecondSouvenir);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ApplyPowerAction {
    pub base: ActionBase,
    /// The power object to apply (in the arena; added to the target's list if new).
    pub power_to_apply: PowerRef,
    /// FAST_MODE: 0.1F.
    pub starting_duration: f32,
}

impl ApplyPowerAction {
    /// `new ApplyPowerAction(target, source, powerToApply, stackAmount)` (:92-94) →
    /// the six-argument constructor with `isFast = false`, effect NONE (:29-82).
    pub fn new(
        g: &mut Game,
        target: Option<Creature>,
        source: Option<Creature>,
        power: Power,
        stack_amount: i32,
    ) -> Self {
        let power_id = power.id;
        let p = g.powers.alloc(power);
        let mut base = ActionBase::default();
        // FAST_MODE
        let starting_duration = 0.1f32;
        base.set_values(target, source, stack_amount);
        base.duration = starting_duration;
        let mut a = ApplyPowerAction {
            base,
            power_to_apply: p,
            starting_duration,
        };
        // :43-47 Snake Skull: +1 to a Poison the player applies to another creature (`target !=
        // source` compares references: the creatures). `getRelic("Snake Skull").flash()`:
        // cosmetic. An id read: no Ironclad holds the relic (it is the Silent's).
        if has_relic(g, RelicId::SnakeSkull)
            && source.is_some_and(|s| s.is_player())
            && target != source
            && power_id == PowerId::Poison
        {
            g.powers[p].amount += 1;
            a.base.amount += 1;
        }
        // :49-73: every skill in the four piles costs 0 for the rest of the combat (cards in
        // limbo, the card queue or an effect are not visited).
        if power_id == PowerId::Corruption {
            for pile in [Pile::Hand, Pile::Draw, Pile::Discard, Pile::Exhaust] {
                for i in 0..card_group::pile(g, pile).len() {
                    let c = card_group::pile(g, pile)[i];
                    if g.cards[c].card_type() == CardType::Skill {
                        abstract_card::modify_cost_for_combat(&mut g.cards[c], -9);
                    }
                }
            }
        }
        a.base.action_type = Some(ActionType::Power);
        if monster_group::are_monsters_basically_dead(g) {
            a.base.duration = 0.0;
            a.starting_duration = 0.0;
            a.base.is_done = true;
        }
        a
    }
}

impl ActionClass for ApplyPowerAction {
    const CLASS: &'static str = "actions.common.ApplyPowerAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("powerToApply", FieldType::Power),
        FieldDecl::countdown("startingDuration", FieldType::Float),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:102-265).
    fn update(&mut self, g: &mut Game) {
        let Some(target) = self.base.target.filter(|&t| !is_dead_or_escaped(g, t)) else {
            self.base.is_done = true;
            return;
        };
        let p = self.power_to_apply;
        if self.base.duration == self.starting_duration {
            let id = g.powers[p].id;
            // Not Java (docs/PORTING.md step 7): a power of an unported class (a stub, or
            // PoisonPower before its flip; reached through `Power::base` with its id, which the
            // deprecated constructors cannot see), or an id with no class at all, stops the
            // episode naming it, before any hook, stack, add or RNG draw. For a ported class one
            // table read.
            if !powers::is_implemented(id) {
                crate::content_missing(g, id.java_id());
                self.base.is_done = true;
                return;
            }
            if id == PowerId::NoDraw && has_power(g, target, id) {
                self.base.is_done = true;
                return;
            }
            if let Some(source) = self.base.source {
                // :112-114, an enhanced-for over `source.powers`.
                let mut i = 0;
                while i < g.core(source).powers.len() {
                    let len_before = g.core(source).powers.len();
                    let sp = g.core(source).powers[i];
                    powers::on_apply_power(g, sp, p, target, source);
                    i += 1;
                    cme_guard!(len_before, g.core(source).powers.len(), i);
                }
            }
            if let Some(belt) = get_relic(g, RelicId::ChampionBelt)
                && self.base.source.is_some_and(|s| s.is_player())
                && Some(target) != self.base.source
                && id == PowerId::Vulnerable
                && !has_power(g, target, PowerId::Artifact)
            {
                // `getRelic("Champion Belt")`: the first one.
                relics::on_trigger_target(g, belt, target);
            }
            if !target.is_player() && is_dead_or_escaped(g, target) {
                self.base.duration = 0.0;
                self.base.is_done = true;
                return;
            }
            // :132-144: Ginger negates Weak on the player, Turnip Frail, like the Artifact branch
            // below (two calls in all) without its power trigger. `flash()`: cosmetic.
            if has_relic(g, RelicId::Ginger) && target.is_player() && id == PowerId::Weakened {
                add_to_top(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
                self.base.duration -= TICK;
                return;
            }
            if has_relic(g, RelicId::Turnip) && target.is_player() && id == PowerId::Frail {
                add_to_top(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
                self.base.duration -= TICK;
                return;
            }
            // :146-153. The type is the power object's (a negative StrengthPower is a DEBUFF).
            if let Some(artifact) = get_power(g, target, PowerId::Artifact)
                && g.powers[p].ty == PowerType::Debuff
            {
                add_to_top(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
                // `duration -= Gdx.graphics.getDeltaTime()` (the harness tick), so the next call
                // skips the first-call block and ends in `tickDuration`: two calls in all.
                self.base.duration -= TICK;
                // NULLIFY_SFX, flashWithoutSound: cosmetic
                if coverage::COMPILED {
                    count_negated(g, id);
                }
                // `getPower("Artifact")`: the first Artifact in the list.
                powers::on_specific_trigger(g, artifact);
                return;
            }
            // FlashAtkImgEffect: cosmetic
            let mut has_buff_already = false;
            // :158-209, an enhanced-for over `target.powers`.
            let mut i = 0;
            while i < g.core(target).powers.len() {
                let len_before = g.core(target).powers.len();
                let q = g.core(target).powers[i];
                // Ids are compared as Java strings (every bomb's is its own,
                // `powers::java_id_equals`); Night Terror (Nightmare's power) never stacks.
                if powers::java_id_equals(g, q, p) && g.powers[q].id != PowerId::NightTerror {
                    if coverage::COMPILED {
                        count_stack(g, q, p);
                    }
                    powers::stack_power(g, q, self.base.amount);
                    // flash, PowerBuff/DebuffEffect texts: cosmetic
                    powers::update_description(g, q);
                    has_buff_already = true;
                    on_modify_power(g);
                }
                i += 1;
                cme_guard!(len_before, g.core(target).powers.len(), i);
            }
            // DEBUFF: useFastShakeAnimation: cosmetic
            if !has_buff_already {
                g.core_mut(target).powers.push(p);
                // Collections.sort(powers): stable, by priority (AbstractPower.compareTo).
                let mut list = std::mem::take(&mut g.core_mut(target).powers);
                list.sort_by_key(|&q| g.powers[q].priority);
                g.core_mut(target).powers = list;
                if coverage::COMPILED && g.core(target).powers.last() != Some(&p) {
                    cov!(g, Cov::PowerSortMovedNewPower);
                }
                powers::on_initial_application(g, p);
                // flash, effects: cosmetic
                on_modify_power(g);
                // POWERFUL achievement: not modelled
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.power(self.power_to_apply),
            Value::f32(self.starting_duration),
        ]
    }

    /// The power's card-valued fields (canonical traversal step 4: inside a `power` field;
    /// StasisPower's `card` while ApplyStasisAction's ApplyPowerAction waits).
    fn visit_cards(&self, g: &Game, v: &mut dyn FnMut(CardRef)) {
        powers::visit_f_cards(&g.powers[self.power_to_apply].data, v);
    }
}
