//! Java: com/megacrit/cardcrawl/relics/PhilosopherStone.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::dungeons::abstract_dungeon::on_modify_power;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::monsters::MonRef;
use crate::powers::{self, Power, strength_power};
use crate::relics::RelicClass;

/// `PhilosopherStone`.
pub struct PhilosopherStone;

/// The generated id the class registers under (`RelicId::PhilosophersStone`).
pub const ID: RelicId = RelicId::PhilosophersStone;

// `new PhilosopherStone()` (:14-16): `Relic::make_copy` builds the object from the jar dump.

/// `AbstractCreature.addPower(powerToApply)` (J:core/AbstractCreature.java:548-575) on a
/// monster (listed or pending): stack onto every power with the same id (`stackPower`,
/// `updateDescription`), else append, with no sort and no `onInitialApplication` (unlike
/// `ApplyPowerAction`); the player-only POWERFUL achievement count does not apply. An
/// enhanced-for over `powers`. (Red Skull has the player's copy.)
fn add_power(g: &mut Game, m: MonRef, power: Power) {
    let c = Creature::Monster(m);
    let id = power.id;
    let amount = power.amount;
    let mut has_buff_already = false;
    let mut i = 0;
    while i < g.core(c).powers.len() {
        let cme_len = g.core(c).powers.len();
        let q = g.core(c).powers[i];
        if g.powers[q].id == id {
            powers::stack_power(g, q, amount);
            powers::update_description(g, q);
            has_buff_already = true;
        }
        i += 1;
        crate::cme_guard!(cme_len, g.core(c).powers.len(), i);
    }
    if !has_buff_already {
        let r = g.powers.alloc(power);
        g.core_mut(c).powers.push(r);
    }
}

impl RelicClass for PhilosopherStone {
    /// Everything it creates (RelicAboveCreatureAction, StrengthPower) is ported, and its
    /// acquisition hooks (track E).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:32-39): an enhanced-for over `getMonsters().monsters` (every monster
    /// of the list): a placeholder at the top and Strength 1 added directly (`addPower`, no
    /// action); then `onModifyPower()`.
    fn at_battle_start(g: &mut Game, _i: usize) {
        let mut mi = 0;
        while let Some(m) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let pw = strength_power::new(Creature::Monster(m), 1);
            add_power(g, m, pw);
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
        on_modify_power(g);
    }

    /// `onSpawnMonster(monster)` (:42-45): Strength 1 added directly to the spawn (still
    /// pending: `SpawnMonsterAction` calls the hook before the insertion, `SummonGremlinAction`
    /// in its constructor, J:actions/unique/SummonGremlinAction.java:40-42), then
    /// `onModifyPower()`. Those two callers are ported; two more Java callers must call this
    /// hook when they are ported: `ReviveMonsterAction`
    /// (J:actions/common/ReviveMonsterAction.java:43) and `Darkling.changeState`
    /// (J:monsters/beyond/Darkling.java:126). `SpawnDaggerAction`
    /// (Reptomancer) does not call it: it checks `hasRelic("Philosopher's Stone")` itself
    /// (J:actions/unique/SpawnDaggerAction.java:42).
    fn on_spawn_monster(g: &mut Game, _i: usize, m: MonRef) {
        let pw = strength_power::new(Creature::Monster(m), 1);
        add_power(g, m, pw);
        on_modify_power(g);
    }

    /// `onEquip()` (:48-50): `energy.energyMaster++`. A combat spec obtains its relics without
    /// `onEquip` (`instantObtain(p, slot, false)`, DESIGN §7.8 step 3, on both sides) and sets
    /// `energy_master` itself.
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_add(1);
    }

    /// `onUnequip()` (:53-55): `energy.energyMaster--`.
    fn on_unequip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_sub(1);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:19-21): text
    //   updateDescription (:24-29): text
    //   makeCopy (:58-60): the constructor (`new`)
}
