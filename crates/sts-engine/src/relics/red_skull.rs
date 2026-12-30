//! Java: com/megacrit/cardcrawl/relics/RedSkull.java, with its anonymous action
//! `relics.RedSkull$1` [CALLS(single)] ([`RedSkull1`]).

use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::actions::{Action, ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::cards::card_group;
use crate::creature::Creature;
use crate::dungeons::abstract_dungeon::on_modify_power;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::RelicId;
use crate::powers::{self, Power, strength_power};
use crate::relics::{RelicClass, RelicData};

/// `RedSkull`.
pub struct RedSkull;

/// The generated id the class registers under (`RelicId::RedSkull`).
pub const ID: RelicId = RelicId::RedSkull;

crate::java_fields! {
    /// J:relics/RedSkull.java:14
    pub struct Fields {
        is_active: bool = "isActive",
    }
}

// `new RedSkull()` (:16-18): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for RedSkull {
    /// Ported in full (M2 R1), with its anonymous action.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers: `isActive = false` (:14).
    fn new_data() -> RelicData {
        RelicData::RedSkull(Fields { is_active: false })
    }

    /// `atBattleStart()` (:26-43): clears `isActive` and queues the anonymous check
    /// ([`RedSkull1`]) at the bottom, after the opening draw.
    fn at_battle_start(g: &mut Game, i: usize) {
        Self::f_mut(g, i).is_active = false;
        add_to_bottom(g, Action::RedSkull1(RedSkull1::new(i)));
    }

    /// `onBloodied()` (:46-56): in combat and not yet active, `ApplyPowerAction(p, p,
    /// StrengthPower(p, 3), 3)` on top, then a RelicAbove placeholder above it; then
    /// `hand.applyPowers()`.
    fn on_bloodied(g: &mut Game, i: usize) {
        // flash, pulse = true: cosmetic
        if !Self::f(g, i).is_active && g.room.phase == RoomPhase::Combat {
            let p = strength_power::new(Creature::Player, 3);
            let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, 3);
            add_to_top(g, Action::ApplyPower(a));
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            Self::f_mut(g, i).is_active = true;
            card_group::apply_powers_hand(g);
        }
    }

    /// `onNotBloodied()` (:59-68): in combat and active, `ApplyPowerAction(p, p,
    /// StrengthPower(p, -3), -3)` on top; then, in or out of combat, `isActive = false` and
    /// `hand.applyPowers()`.
    fn on_not_bloodied(g: &mut Game, i: usize) {
        if Self::f(g, i).is_active && g.room.phase == RoomPhase::Combat {
            let p = strength_power::new(Creature::Player, -3);
            let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, -3);
            add_to_top(g, Action::ApplyPower(a));
        }
        // stopPulse: cosmetic
        Self::f_mut(g, i).is_active = false;
        card_group::apply_powers_hand(g);
    }

    /// `onVictory()` (:71-74): `pulse` is render state.
    fn on_victory(g: &mut Game, i: usize) {
        Self::f_mut(g, i).is_active = false;
    }

    fn battle_start_action(i: usize) -> Option<Action> {
        Some(Action::RedSkull1(RedSkull1::new(i)))
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:21-23): text
    //   makeCopy (:77-79): the constructor (`new`)
}

/// `AbstractCreature.addPower(powerToApply)` (J:core/AbstractCreature.java:548-575) on the
/// player: stack onto every power with the same id (`stackPower`, `updateDescription`), else
/// append, with no sort and no `onInitialApplication` (unlike `ApplyPowerAction`); the POWERFUL
/// achievement count is not modelled. An enhanced-for over `powers`.
fn add_power_to_player(g: &mut Game, power: Power) {
    let id = power.id;
    let amount = power.amount;
    let mut has_buff_already = false;
    let mut i = 0;
    while i < g.player.c.powers.len() {
        let cme_len = g.player.c.powers.len();
        let q = g.player.c.powers[i];
        if g.powers[q].id == id {
            powers::stack_power(g, q, amount);
            powers::update_description(g, q);
            has_buff_already = true;
        }
        i += 1;
        crate::cme_guard!(cme_len, g.player.c.powers.len(), i);
    }
    if !has_buff_already {
        let r = g.powers.alloc(power);
        g.player.c.powers.push(r);
    }
}

/// The anonymous action `RedSkull.atBattleStart()` queues (:28-42), `relics.RedSkull$1`. Its one
/// field is the synthetic `this$0` (the relic), which the oracle does not dump: it is kept as the
/// relic's index in `player.relics` (acquisition order does not change in combat).
#[derive(Clone, Debug, PartialEq)]
pub struct RedSkull1 {
    pub base: ActionBase,
    /// `this$0`: the relic's index in `player.relics`.
    pub relic: usize,
}

impl RedSkull1 {
    /// The implicit constructor: the `AbstractGameAction` field initialisers only.
    pub fn new(relic: usize) -> Self {
        RedSkull1 {
            base: ActionBase::default(),
            relic,
        }
    }
}

impl ActionClass for RedSkull1 {
    const CLASS: &'static str = "relics.RedSkull$1";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:30-41): bloodied at the start of combat and not yet active, the player gets
    /// Strength 3 directly through `addPower` (no ApplyPowerAction), a RelicAbove placeholder on
    /// top, `isActive = true` and `onModifyPower()`.
    fn update(&mut self, g: &mut Game) {
        let i = self.relic;
        if !RedSkull::f(g, i).is_active && g.player.c.is_bloodied {
            // flash, pulse = true: cosmetic
            let p = strength_power::new(Creature::Player, 3);
            add_power_to_player(g, p);
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            RedSkull::f_mut(g, i).is_active = true;
            on_modify_power(g);
        }
        self.base.is_done = true;
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:relics/RedSkull.java:28-42, J:core/AbstractCreature.java:548-575): the
    //! anonymous action adds Strength through `addPower`, which appends without the sort and
    //! `onInitialApplication` of `ApplyPowerAction` (lockstep cannot tell the two apart while
    //! every player power has the base priority), and stacks onto an existing Strength.

    use super::*;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::powers::frail_power;
    use crate::spec::{CombatSpec, RelicEntry, start_combat};
    use crate::trace::TraceOpts;

    /// A Cultist combat at its first decision with Red Skull after Burning Blood, at `hp`/80.
    fn game(hp: i32) -> Game {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        spec.hp = hp;
        spec.relics.push(RelicEntry {
            id: ID,
            counter: None,
            used_up: None,
            grayscale: None,
            card: None,
        });
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(
            crate::settle::run_until_decision(&mut g),
            crate::settle::Decision::CombatTurn
        );
        g
    }

    fn player_powers(g: &Game) -> Vec<(PowerId, i32)> {
        g.player
            .c
            .powers
            .iter()
            .map(|&p| (g.powers[p].id, g.powers[p].amount))
            .collect()
    }

    /// Bloodied at the start of combat: Strength 3 and `isActive`; not bloodied: nothing.
    #[test]
    fn battle_start_check() {
        let g = game(40);
        assert!(g.player.c.is_bloodied);
        assert_eq!(player_powers(&g), [(PowerId::Strength, 3)]);
        assert!(RedSkull::f(&g, 1).is_active);
        let g = game(41);
        assert!(!g.player.c.is_bloodied);
        assert!(player_powers(&g).is_empty());
        assert!(!RedSkull::f(&g, 1).is_active);
    }

    /// :30-41 on one call: Strength appended after a priority-10 Frail (no sort), a RelicAbove
    /// placeholder on top, `isActive` set; a second run (active) and a run while not bloodied do
    /// nothing but finish; an existing Strength is stacked, not duplicated.
    #[test]
    fn update_adds_power_without_sort_and_stacks() {
        let mut g = game(80);
        let frail = g.powers.alloc(frail_power::new(Creature::Player, 1, false));
        g.player.c.powers.push(frail);
        let mut a = RedSkull1::new(1);
        a.update(&mut g);
        assert!(a.base.is_done);
        assert_eq!(player_powers(&g), [(PowerId::Frail, 1)], "not bloodied");
        g.player.c.is_bloodied = true;
        let n = g.am.actions.len();
        let mut a = RedSkull1::new(1);
        a.update(&mut g);
        assert!(a.base.is_done);
        assert_eq!(
            player_powers(&g),
            [(PowerId::Frail, 1), (PowerId::Strength, 3)]
        );
        assert_eq!(g.am.actions.len(), n + 1);
        assert_eq!(
            g.am.actions.front().map(Action::class),
            Some(CosmeticClass::RelicAboveCreature.java_class())
        );
        assert!(RedSkull::f(&g, 1).is_active);
        RedSkull1::new(1).update(&mut g);
        assert_eq!(player_powers(&g).len(), 2, "already active");
        RedSkull::f_mut(&mut g, 1).is_active = false;
        RedSkull1::new(1).update(&mut g);
        assert_eq!(
            player_powers(&g),
            [(PowerId::Frail, 1), (PowerId::Strength, 6)]
        );
    }
}
