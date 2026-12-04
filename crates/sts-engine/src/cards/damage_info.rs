//! Java: com/megacrit/cardcrawl/cards/DamageInfo.java

use crate::actions::common::damage_all_enemies_action::MultiDamage;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::monsters::MonRef;
use crate::num::jfloor;
use crate::powers;

/// `DamageInfo` (J:cards/DamageInfo.java:9-15). `name` is display-only and not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DamageInfo {
    pub owner: Option<Creature>,
    pub ty: DamageType,
    pub base: i32,
    pub output: i32,
    pub is_modified: bool,
}

impl DamageInfo {
    /// `new DamageInfo(damageSource, base, type)` (:17-22).
    pub fn new(owner: Option<Creature>, base: i32, ty: DamageType) -> Self {
        DamageInfo {
            owner,
            ty,
            base,
            output: base,
            is_modified: false,
        }
    }

    /// `new DamageInfo(owner, base)`: NORMAL (:24-26).
    pub fn normal(owner: Option<Creature>, base: i32) -> Self {
        Self::new(owner, base, DamageType::Normal)
    }
}

/// Where a `DamageAction` finds its `DamageInfo`. Java actions hold the object itself; a
/// monster's move actions hold one of the monster's own `damage` list entries, which the
/// monster's `applyPowers` keeps rewriting until the action executes (DESIGN §2.3), so those are
/// read by index at execution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageInfoRef {
    Owned(DamageInfo),
    MonsterMove { m: MonRef, idx: usize },
}

impl DamageInfoRef {
    pub fn get(&self, g: &Game) -> DamageInfo {
        match *self {
            DamageInfoRef::Owned(i) => i,
            DamageInfoRef::MonsterMove { m, idx } => g.mons.get(m).damage[idx],
        }
    }
}

/// `DamageInfo.applyPowers(owner, target)` (:28-117), on `info` in place.
pub fn apply_powers(g: &Game, info: &mut DamageInfo, owner: Creature, target: Creature) {
    info.output = info.base;
    info.is_modified = false;
    let mut tmp = info.output as f32;
    let is_player_owner = matches!(owner, Creature::Player);
    if !is_player_owner {
        // :33-39 Endless DeadlyEnemies blight: not in scope.
        for &p in &g.core(owner).powers {
            tmp = powers::at_damage_give(g, p, tmp, info.ty, None);
            if info.base != tmp as i32 {
                info.is_modified = true;
            }
        }
        for &p in &g.core(target).powers {
            tmp = powers::at_damage_receive(g, p, tmp, info.ty, None);
            if info.base != tmp as i32 {
                info.is_modified = true;
            }
        }
        // :55 `tmp = AbstractDungeon.player.stance.atDamageReceive(tmp, this.type)`: the
        // player's stance whoever the target is (NeutralStance returns its input's bits).
        tmp = crate::stances::at_damage_receive(g.player.stance.id(), tmp, info.ty);
        if info.base != tmp as i32 {
            info.is_modified = true;
        }
        for &p in &g.core(owner).powers {
            tmp = powers::at_damage_final_give(g, p, tmp, info.ty, None);
            if info.base != tmp as i32 {
                info.is_modified = true;
            }
        }
        for &p in &g.core(target).powers {
            tmp = powers::at_damage_final_receive(g, p, tmp, info.ty, None);
            if info.base != tmp as i32 {
                info.is_modified = true;
            }
        }
        info.output = jfloor(tmp);
        if info.output < 0 {
            info.output = 0;
        }
    } else {
        for &p in &g.core(owner).powers {
            tmp = powers::at_damage_give(g, p, tmp, info.ty, None);
            if info.base != tmp as i32 {
                info.is_modified = true;
            }
        }
        // :86 `tmp = AbstractDungeon.player.stance.atDamageGive(tmp, this.type)`.
        tmp = crate::stances::at_damage_give(g.player.stance.id(), tmp, info.ty, None);
        if info.base != tmp as i32 {
            info.is_modified = true;
        }
        for &p in &g.core(target).powers {
            tmp = powers::at_damage_receive(g, p, tmp, info.ty, None);
            if info.base != tmp as i32 {
                info.is_modified = true;
            }
        }
        for &p in &g.core(owner).powers {
            tmp = powers::at_damage_final_give(g, p, tmp, info.ty, None);
            if info.base != tmp as i32 {
                info.is_modified = true;
            }
        }
        for &p in &g.core(target).powers {
            tmp = powers::at_damage_final_receive(g, p, tmp, info.ty, None);
            if info.base != tmp as i32 {
                info.is_modified = true;
            }
        }
        info.output = jfloor(tmp);
        if info.output < 0 {
            info.output = 0;
        }
    }
}

/// `DamageInfo.createDamageMatrix(baseDamage, isPureDamage)` (J:cards/DamageInfo.java:149-162):
/// one `new DamageInfo(player, baseDamage)` (NORMAL) per room monster, through
/// `applyPowers(player, monster)` unless pure. Its callers: DamageAllEnemiesAction's
/// `baseDamage` constructor, CombustPower and the Explosive Potion (pure). The new array is in
/// `g.damage_arrays`.
pub fn create_damage_matrix(g: &mut Game, base_damage: i32, is_pure_damage: bool) -> MultiDamage {
    let n = g.mons.list.len();
    let ret = g.damage_arrays.alloc(n);
    for i in 0..n {
        let mut info = DamageInfo::normal(Some(Creature::Player), base_damage);
        if !is_pure_damage {
            let m = Creature::Monster(g.mons.list[i].r);
            apply_powers(g, &mut info, Creature::Player, m);
        }
        g.damage_arrays.get_mut(ret)[i] = info.output;
    }
    ret
}

/// `DamageInfo.createDamageMatrix(baseDamage, isPureDamage, isOrbDamage)` (:164-176): orb
/// damage to every room monster. One `new DamageInfo(player, baseDamage)` each, with **no**
/// `applyPowers` whatever `isPureDamage` says (the parameter is not read), and for a monster
/// with Lock-On (`hasPower("Lockon")`, by id) when `isOrbDamage`,
/// `output = (int)(base * 1.5F)` (the int widened to float, one float32 multiplication,
/// truncated towards zero). Its two callers pass `(info.base, true, true)`: the hit-all branches
/// of `LightningOrbEvokeAction` and `LightningOrbPassiveAction`
/// (J:actions/defect/LightningOrbEvokeAction.java:55, LightningOrbPassiveAction.java:57). The
/// new array is in `g.damage_arrays`.
pub fn create_damage_matrix_orb(
    g: &mut Game,
    base_damage: i32,
    _is_pure_damage: bool,
    is_orb_damage: bool,
) -> MultiDamage {
    let n = g.mons.list.len();
    let ret = g.damage_arrays.alloc(n);
    for i in 0..n {
        let mut info = DamageInfo::normal(Some(Creature::Player), base_damage);
        let m = Creature::Monster(g.mons.list[i].r);
        if is_orb_damage && crate::creature::has_power(g, m, crate::generated::ids::PowerId::Lockon)
        {
            info.output = (info.base as f32 * 1.5_f32) as i32;
        }
        g.damage_arrays.get_mut(ret)[i] = info.output;
    }
    ret
}

/// `DamageInfo.applyEnemyPowersOnly(target)` (:119-142), on `info` in place (the Fire Potion's
/// THORNS damage): every hook gets `this.output` (the base, widened to float), not the running
/// value, so only the last power's final-receive counts (notes/design.md; the num goldens pin
/// the rule).
pub fn apply_enemy_powers_only(g: &Game, info: &mut DamageInfo, target: Creature) {
    info.output = info.base;
    info.is_modified = false;
    let mut tmp = info.output as f32;
    for &p in &g.core(target).powers {
        tmp = powers::at_damage_receive(g, p, info.output as f32, info.ty, None);
        if info.base != info.output {
            info.is_modified = true;
        }
    }
    for &p in &g.core(target).powers {
        tmp = powers::at_damage_final_receive(g, p, info.output as f32, info.ty, None);
        if info.base != info.output {
            info.is_modified = true;
        }
    }
    if tmp < 0.0 {
        tmp = 0.0;
    }
    info.output = jfloor(tmp);
}
