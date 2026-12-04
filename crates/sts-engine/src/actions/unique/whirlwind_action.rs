//! Java: com/megacrit/cardcrawl/actions/unique/WhirlwindAction.java   [CALLS(single)]
//!
//! **The X-cost pattern** (Whirlwind; later X-cost actions copy it). The card's `use` passes
//! `freeToPlayOnce` and `energyOnUse`: `GameActionManager` set `card.energyOnUse` from the card
//! queue item (the energy when the input was given, J:actions/GameActionManager.java:233) and
//! `AbstractPlayer.useCard` lowered it to `EnergyPanel.totalCount` if that is now smaller and the
//! card does not ignore it (J:characters/AbstractPlayer.java:1557-1559); an autoplayed X card
//! has `freeToPlayOnce` set there (:1561-1563). An X card's `costForTurn` is -1, so `useCard`
//! spends nothing (:1575); this action spends **all** of `EnergyPanel.totalCount` (not
//! `effect`) unless the card was free. `effect` is `energyOnUse` (or `totalCount` for -1), plus
//! 2 with Chemical X (`hasRelic`); `effect <= 0` does nothing, not even spend.
//!
//! The class declares its own private `damageType`, which shadows the base field: the base
//! `damageType` stays null.

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::{
    DamageAllEnemiesAction, MultiDamage, int_list,
};
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::characters::abstract_player::{self, has_relic};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::RelicId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;

#[derive(Clone, Debug, PartialEq)]
pub struct WhirlwindAction {
    pub base: ActionBase,
    /// The public `int[] multiDamage` (a copy of the card's array; `None` while null). Every
    /// hit's DamageAllEnemiesAction shares it, as in Java.
    pub multi_damage: Option<MultiDamage>,
    pub free_to_play_once: bool,
    /// The shadowing subclass field `damageType`.
    pub damage_type: DamageType,
    /// `AbstractPlayer p`.
    pub p: Creature,
    pub energy_on_use: i32,
}

impl WhirlwindAction {
    /// `new WhirlwindAction(p, multiDamage, damageType, freeToPlayOnce, energyOnUse)` (:21-29).
    pub fn new(
        multi_damage: Option<MultiDamage>,
        damage_type: DamageType,
        free_to_play_once: bool,
        energy_on_use: i32,
    ) -> Self {
        let base = ActionBase {
            duration: ACTION_DUR_XFAST,
            action_type: Some(ActionType::Special),
            ..ActionBase::default()
        };
        WhirlwindAction {
            base,
            multi_damage,
            free_to_play_once,
            damage_type,
            p: Creature::Player,
            energy_on_use,
        }
    }
}

impl ActionClass for WhirlwindAction {
    const CLASS: &'static str = "actions.unique.WhirlwindAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("multiDamage", FieldType::IntList),
        FieldDecl::new("freeToPlayOnce", FieldType::Bool),
        FieldDecl::new("damageType", FieldType::Enum),
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("energyOnUse", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:31-61).
    fn update(&mut self, g: &mut Game) {
        let mut effect = g.player.energy;
        if self.energy_on_use != -1 {
            effect = self.energy_on_use;
        }
        if has_relic(g, RelicId::ChemicalX) {
            // A Java int `+=`: wraps at i32::MAX (a spec's energy can be that large).
            effect = effect.wrapping_add(2);
            // getRelic("Chemical X").flash(): cosmetic
        }
        if effect > 0 {
            for i in 0..effect {
                if i == 0 {
                    add_to_bottom(g, Action::Sfx(SfxAction::new()));
                    // VFXAction(WhirlwindEffect, 0.0F)
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                }
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                // VFXAction(p, CleaveEffect, 0.0F)
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let a = DamageAllEnemiesAction::new(
                    Some(self.p),
                    self.multi_damage,
                    self.damage_type,
                    true,
                );
                add_to_bottom(g, Action::DamageAllEnemies(a));
            }
            if !self.free_to_play_once {
                // `p.energy.use(EnergyPanel.totalCount)`
                let e = g.player.energy;
                abstract_player::energy_use(g, e);
            }
        }
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            int_list(cx, self.multi_damage),
            Value::Bool(self.free_to_play_once),
            Value::str(self.damage_type.java_name()),
            cx.creature(Some(self.p)),
            Value::Int(self.energy_on_use as i64),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/WhirlwindAction.java:31-61): the X-cost control flow that
    //! lockstep cannot reach while Chemical X is not ported (a spec cannot hold it), and the
    //! int wrap of `effect += 2` at `energyOnUse = i32::MAX`.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::relics::Relic;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game(chemical_x: bool, energy: i32) -> Game {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        g.am.actions.clear();
        if chemical_x {
            g.player.relics.push(Relic::make_copy(RelicId::ChemicalX));
        }
        g.player.energy = energy;
        g
    }

    /// Runs one `WhirlwindAction`; returns the queued classes' short names.
    fn run(g: &mut Game, free: bool, energy_on_use: i32) -> Vec<&'static str> {
        let n = g.mons.list.len();
        let md = Some(g.damage_arrays.filled(5, n));
        let mut a = Action::Whirlwind(WhirlwindAction::new(
            md,
            DamageType::Normal,
            free,
            energy_on_use,
        ));
        a.update(g);
        assert!(a.is_done(), "done on its one call");
        g.am.actions
            .iter()
            .map(|a| a.class().rsplit('.').next().unwrap())
            .collect()
    }

    fn hits(q: &[&str]) -> usize {
        q.iter().filter(|c| **c == "DamageAllEnemiesAction").count()
    }

    #[test]
    fn effect_is_energy_on_use_or_total_count_and_spends_all_energy() {
        // energyOnUse wins over totalCount; the whole panel is spent, not `effect`.
        let mut g = game(false, 4);
        let q = run(&mut g, false, 2);
        assert_eq!(hits(&q), 2);
        assert_eq!(
            &q[..5],
            [
                "SFXAction",
                "VFXAction",
                "SFXAction",
                "VFXAction",
                "DamageAllEnemiesAction"
            ]
        );
        assert_eq!(q.len(), 2 + 3 * 2);
        assert_eq!(g.player.energy, 0);
        // energyOnUse -1: EnergyPanel.totalCount.
        let mut g = game(false, 3);
        assert_eq!(hits(&run(&mut g, false, -1)), 3);
        assert_eq!(g.player.energy, 0);
    }

    #[test]
    fn free_to_play_spends_nothing_and_zero_effect_does_nothing() {
        let mut g = game(false, 3);
        assert_eq!(hits(&run(&mut g, true, 3)), 3);
        assert_eq!(g.player.energy, 3);
        let mut g = game(false, 0);
        assert!(run(&mut g, false, 0).is_empty());
        assert_eq!(g.player.energy, 0);
    }

    #[test]
    fn chemical_x_adds_two_and_wraps_at_int_max() {
        let mut g = game(true, 1);
        assert_eq!(hits(&run(&mut g, false, 1)), 3);
        assert_eq!(g.player.energy, 0);
        // Chemical X at energy 0: effect 2, and useEnergy(0) leaves 0.
        let mut g = game(true, 0);
        assert_eq!(hits(&run(&mut g, false, 0)), 2);
        // i32::MAX + 2 wraps negative: nothing queued, nothing spent.
        let mut g = game(true, 5);
        assert!(run(&mut g, false, i32::MAX).is_empty());
        assert_eq!(g.player.energy, 5);
    }
}
