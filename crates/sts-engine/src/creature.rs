//! Java: com/megacrit/cardcrawl/core/AbstractCreature.java — the fields every creature has and
//! the base-class methods the player and monsters share.

use crate::cards::damage_info::DamageInfo;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::monsters::MonRef;
use crate::num::jfloor;
use crate::powers::{self, PowerRef};
use crate::relics;

/// A reference to a creature: Java's `AbstractCreature` object references.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Creature {
    Player,
    Monster(MonRef),
}

impl Creature {
    pub fn is_player(self) -> bool {
        matches!(self, Creature::Player)
    }

    pub fn monster(self) -> Option<MonRef> {
        match self {
            Creature::Monster(m) => Some(m),
            Creature::Player => None,
        }
    }
}

/// The `AbstractCreature` fields game logic reads (J:core/AbstractCreature.java:43-79).
#[derive(Debug, PartialEq)]
pub struct CreatureCore {
    pub is_player: bool,
    pub hp: i32,
    pub max_hp: i32,
    pub block: i32,
    /// `powers`, in list order (the order has meaning, DESIGN §2.3).
    pub powers: Vec<PowerRef>,
    pub is_dying: bool,
    pub is_dead: bool,
    pub half_dead: bool,
    pub is_escaping: bool,
    pub is_bloodied: bool,
    pub last_damage_taken: i32,
    pub gold: i32,
    pub draw_x: f32,
    pub flip_horizontal: bool,
}

crate::clone_fields!(CreatureCore {
    is_player,
    hp,
    max_hp,
    block,
    powers,
    is_dying,
    is_dead,
    half_dead,
    is_escaping,
    is_bloodied,
    last_damage_taken,
    gold,
    draw_x,
    flip_horizontal,
});

impl CreatureCore {
    pub fn new(is_player: bool) -> Self {
        Self::with_powers(is_player, Vec::with_capacity(8))
    }

    /// [`CreatureCore::new`] with `powers` (empty) as its power list: a spawned monster's, kept
    /// from the reset (`monsters::MonsterBufs`).
    pub fn with_powers(is_player: bool, powers: Vec<PowerRef>) -> Self {
        debug_assert!(powers.is_empty());
        CreatureCore {
            is_player,
            hp: 0,
            max_hp: 0,
            block: 0,
            powers,
            is_dying: false,
            is_dead: false,
            half_dead: false,
            is_escaping: false,
            is_bloodied: false,
            last_damage_taken: 0,
            gold: 0,
            draw_x: 0.0,
            flip_horizontal: false,
        }
    }
}

impl Game {
    pub fn core(&self, c: Creature) -> &CreatureCore {
        match c {
            Creature::Player => &self.player.c,
            Creature::Monster(m) => &self.mons.get(m).c,
        }
    }

    pub fn core_mut(&mut self, c: Creature) -> &mut CreatureCore {
        match c {
            Creature::Player => &mut self.player.c,
            Creature::Monster(m) => &mut self.mons.get_mut(m).c,
        }
    }
}

/// `getPower(id)` (:827-835): the first power with that id.
pub fn get_power(g: &Game, c: Creature, id: PowerId) -> Option<PowerRef> {
    g.core(c)
        .powers
        .iter()
        .copied()
        .find(|&p| g.powers[p].id == id)
}

/// `hasPower(id)` (:837-845).
pub fn has_power(g: &Game, c: Creature, id: PowerId) -> bool {
    get_power(g, c, id).is_some()
}

/// `isDeadOrEscaped()` (:847-860): dying or half dead, or an escaping monster.
pub fn is_dead_or_escaped(g: &Game, c: Creature) -> bool {
    let k = g.core(c);
    if !k.is_dying && !k.half_dead {
        !k.is_player && k.is_escaping
    } else {
        true
    }
}

/// `decrementBlock(info, damageAmount)` (:179-212).
pub fn decrement_block(
    g: &mut Game,
    c: Creature,
    info: &DamageInfo,
    mut damage_amount: i32,
) -> i32 {
    if info.ty != DamageType::HpLoss && g.core(c).block > 0 {
        // screenShake: cosmetic
        let block = g.core(c).block;
        if damage_amount > block {
            damage_amount -= block;
            lose_block_all(g, c);
            broke_block(g, c);
        } else if damage_amount == block {
            damage_amount = 0;
            lose_block_all(g, c);
            broke_block(g, c);
        } else {
            lose_block(g, c, damage_amount, false);
            damage_amount = 0;
        }
    }
    damage_amount
}

/// `brokeBlock()` (:167-177).
fn broke_block(g: &mut Game, c: Creature) {
    if let Creature::Monster(m) = c {
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            relics::on_block_broken(g, i, m);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
    }
    // HbBlockBrokenEffect, sound: cosmetic
}

/// `heal(healAmount, showEffect)` (:408-449), the base version (the player overrides `heal(int)`
/// with a bloodied re-check, [`crate::characters::abstract_player::heal`]).
pub fn heal(g: &mut Game, c: Creature, mut heal_amount: i32, _show_effect: bool) {
    // :409-414 Endless FullBelly blight: not in scope.
    if !g.core(c).is_dying {
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            if g.core(c).is_player {
                heal_amount = relics::on_player_heal(g, i, heal_amount);
            }
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
        let mut i = 0;
        while i < g.core(c).powers.len() {
            let cme_len = g.core(c).powers.len();
            let p = g.core(c).powers[i];
            heal_amount = powers::on_heal(g, p, heal_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.core(c).powers.len(), i);
        }
        let k = g.core_mut(c);
        k.hp += heal_amount;
        if k.hp > k.max_hp {
            k.hp = k.max_hp;
        }
        // (float) comparison: currentHealth > maxHealth / 2.0F
        if (g.core(c).hp as f32) > (g.core(c).max_hp as f32) / 2.0 && g.core(c).is_bloodied {
            g.core_mut(c).is_bloodied = false;
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_not_bloodied(g, i);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
        }
        // healAmount > 0: panelHealEffect, HealEffect, healthBarUpdatedEvent: cosmetic
    }
}

/// `decreaseMaxHealth(amount)` (:228-243): `maxHealth -= amount` (a Java int difference),
/// floored at 1, then `currentHealth` clamped to it. The `amount < 0` branch is logging and
/// `healthBarUpdatedEvent` display.
pub fn decrease_max_health(g: &mut Game, c: Creature, amount: i32) {
    let k = g.core_mut(c);
    k.max_hp = k.max_hp.wrapping_sub(amount);
    if k.max_hp <= 1 {
        k.max_hp = 1;
    }
    if k.hp > k.max_hp {
        k.hp = k.max_hp;
    }
}

/// `increaseMaxHp(amount, showEffect)` (:214-224): `maxHealth += amount` (a Java int sum), then
/// `heal(amount, true)`, the two-argument base overload no subclass overrides (so the player's
/// `heal(int)` bloodied re-check does not run; the base body has its own).
pub fn increase_max_hp(g: &mut Game, c: Creature, amount: i32, _show_effect: bool) {
    // :215 Endless FullBelly blight: not in scope.
    // amount < 0: a logger line only.
    let k = g.core_mut(c);
    k.max_hp = k.max_hp.wrapping_add(amount);
    // TextAboveCreatureEffect: display
    heal(g, c, amount, true);
    // healthBarUpdatedEvent: display
}

/// `addBlock(blockAmount)` (:455-501).
pub fn add_block(g: &mut Game, c: Creature, block_amount: i32) {
    let mut tmp = block_amount as f32;
    if g.core(c).is_player {
        let mut i = 0;
        while i < g.player.relics.len() {
            let cme_len = g.player.relics.len();
            tmp = relics::on_player_gained_block(g, i, tmp);
            i += 1;
            crate::cme_guard!(cme_len, g.player.relics.len(), i);
        }
        if tmp > 0.0 {
            let mut i = 0;
            while i < g.core(c).powers.len() {
                let cme_len = g.core(c).powers.len();
                let p = g.core(c).powers[i];
                powers::on_gained_block(g, p, tmp);
                i += 1;
                crate::cme_guard!(cme_len, g.core(c).powers.len(), i);
            }
        }
    }
    // `for m in room.monsters: for p in m.powers: tmp = p.onPlayerGainedBlock(tmp)` — for any
    // creature's block gain, as Java writes it. The float overload returns MathUtils.floor.
    let mut mi = 0;
    while mi < g.mons.list.len() {
        let cme_len = g.mons.list.len();
        let mut pi = 0;
        while pi < g.mons.list[mi].c.powers.len() {
            let cme_len = g.mons.list[mi].c.powers.len();
            let p = g.mons.list[mi].c.powers[pi];
            tmp = powers::on_player_gained_block(g, p, tmp) as f32;
            pi += 1;
            crate::cme_guard!(cme_len, g.mons.list[mi].c.powers.len(), pi);
        }
        mi += 1;
        crate::cme_guard!(cme_len, g.mons.list.len(), mi);
    }
    let k = g.core_mut(c);
    let before = k.block;
    k.block += jfloor(tmp);
    // IMPERVIOUS achievement: not modelled
    if k.block > 999 {
        k.block = 999;
    }
    if c.is_player() {
        // Not Java: the RL env's block tally (game::Tally).
        let gained = (g.player.c.block - before) as i64;
        g.tally.player_block_gained += gained.max(0);
    }
    // BARRICADED achievement, gainBlockAnimation, blockTextColor: cosmetic
}

/// `loseBlock(amount, noAnimation)` (:503-525).
pub fn lose_block(g: &mut Game, c: Creature, amount: i32, _no_animation: bool) {
    let k = g.core_mut(c);
    k.block -= amount;
    if k.block < 0 {
        k.block = 0;
    }
    // HbBlockBrokenEffect / blockTextColor: cosmetic
}

/// `loseBlock()` (:527-529): all of it.
pub fn lose_block_all(g: &mut Game, c: Creature) {
    let b = g.core(c).block;
    lose_block(g, c, b, false);
}

/// `applyStartOfTurnPowers()` (:577-581).
pub fn apply_start_of_turn_powers(g: &mut Game, c: Creature) {
    let mut i = 0;
    while i < g.core(c).powers.len() {
        let cme_len = g.core(c).powers.len();
        let p = g.core(c).powers[i];
        powers::at_start_of_turn(g, p);
        i += 1;
        crate::cme_guard!(cme_len, g.core(c).powers.len(), i);
    }
}

/// `applyTurnPowers()` (:583-587).
pub fn apply_turn_powers(g: &mut Game, c: Creature) {
    let mut i = 0;
    while i < g.core(c).powers.len() {
        let cme_len = g.core(c).powers.len();
        let p = g.core(c).powers[i];
        powers::during_turn(g, p);
        i += 1;
        crate::cme_guard!(cme_len, g.core(c).powers.len(), i);
    }
}

/// `applyStartOfTurnPostDrawPowers()` (:589-593).
pub fn apply_start_of_turn_post_draw_powers(g: &mut Game, c: Creature) {
    let mut i = 0;
    while i < g.core(c).powers.len() {
        let cme_len = g.core(c).powers.len();
        let p = g.core(c).powers[i];
        powers::at_start_of_turn_post_draw(g, p);
        i += 1;
        crate::cme_guard!(cme_len, g.core(c).powers.len(), i);
    }
}

/// `applyEndOfTurnTriggers()` (:595-603).
pub fn apply_end_of_turn_triggers(g: &mut Game, c: Creature) {
    let is_player = g.core(c).is_player;
    let mut i = 0;
    while i < g.core(c).powers.len() {
        let cme_len = g.core(c).powers.len();
        let p = g.core(c).powers[i];
        if !is_player {
            powers::at_end_of_turn_pre_end_turn_cards(g, p, false);
        }
        powers::at_end_of_turn(g, p, is_player);
        i += 1;
        crate::cme_guard!(cme_len, g.core(c).powers.len(), i);
    }
}
