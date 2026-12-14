//! Java: com/megacrit/cardcrawl/monsters/AbstractMonster.java — the base-class methods.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::{self, add_to_top};
use crate::cards::damage_info::{self, DamageInfo};
use crate::cov;
use crate::coverage::Cov;
use crate::creature::{self, Creature, has_power};
use crate::game::Game;
use crate::generated::enums::{DamageType, Intent, RoomPhase};
use crate::generated::ids::{PowerId, RelicId};
use crate::monsters::{EnemyMoveInfo, MonRef, Monster, monster_group};
use crate::num::jfloor;
use crate::powers;
use crate::relics;
use crate::rng;
use crate::site;
use crate::ui::end_turn_button;
use crate::vfx::{self, Effect};

/// `AbstractMonster.ESCAPE` (:69), the move byte the gremlins escape with (not in the generated
/// `MOVES`, which lists each class's own constants).
pub const ESCAPE: i8 = 99;

/// `setHp(minHp, maxHp)` (:806-818).
pub fn set_hp(g: &mut Game, m: MonRef, min_hp: i32, max_hp: i32) {
    let hp = rng!(
        g,
        MonsterHpRng.random_range(min_hp, max_hp),
        site!("AbstractMonster#setHp")
    );
    // :808-815 Endless ToughEnemies blight, MonsterHunter mod: not in scope
    let c = &mut g.mons.get_mut(m).c;
    c.hp = hp;
    c.max_hp = c.hp;
}

/// `init()` (:719-722): `rollMove()`; `healthBarUpdatedEvent()` is cosmetic.
pub fn init(g: &mut Game, m: MonRef) {
    roll_move(g, m);
}

/// `rollMove()` (:483-485): one `aiRng.random(99)` per call, wasted or not.
pub fn roll_move(g: &mut Game, m: MonRef) {
    // Not Java (`crate::move_dist`): in a group built under Runic Dome the player's belief
    // about the move this roll sets is fixed first, from the monster as it stands; the roll
    // itself is the game's.
    let hidden = g.mons.hidden;
    if hidden {
        // (`crate::world`: a roll over a move never executed reads it, through the script's
        // `lastMove`; a determinized world may have sampled that move. Not a hidden read for the
        // free-kill guard: it re-picks the intent alone, as the `aiRng` draw below.)
        if crate::determinize::samples_move(g, m) {
            crate::world::mark(g, crate::world::WorldRead::MonsterMove);
        }
        crate::move_dist::before_roll(g, m);
    }
    let num = rng!(g, AiRng.random(99), site!("AbstractMonster#rollMove"));
    crate::monsters::get_move(g, m, num);
    if hidden {
        g.probe.rolling = false;
    }
}

/// `this.getMove(AbstractDungeon.aiRng.random(range))`: a script's reroll, the statement as one
/// call (Writhing Mass, J:monsters/beyond/WrithingMass.java:172). Under a probe
/// (`crate::move_dist`, not Java) it is one operation, "the roll again, uniform on
/// `0..=range`", which is how the scripts' reroll cycles are solved instead of walked.
pub fn get_move_random(g: &mut Game, m: MonRef, range: i32, site: crate::draw::Site) {
    if g.probe.on {
        return crate::move_dist::probe_reroll(g, m, 0, range);
    }
    let num = rng!(g, AiRng.random(range), site);
    crate::monsters::get_move(g, m, num);
}

/// `this.getMove(AbstractDungeon.aiRng.random(start, end))`: [`get_move_random`] with the
/// two-argument draw (J:monsters/city/GremlinLeader.java:155).
pub fn get_move_random_range(
    g: &mut Game,
    m: MonRef,
    start: i32,
    end: i32,
    site: crate::draw::Site,
) {
    if g.probe.on {
        return crate::move_dist::probe_reroll(g, m, start, end);
    }
    let num = rng!(g, AiRng.random_range(start, end), site);
    crate::monsters::get_move(g, m, num);
}

/// `setMove(moveName, nextMove, intent, baseDamage, multiplier, isMultiDamage)` (:435-442).
/// `moveName` is display text (read only by `ShowMoveNameAction`'s message) and not kept.
pub fn set_move(
    g: &mut Game,
    m: MonRef,
    next_move: i8,
    intent: Intent,
    base_damage: i32,
    multiplier: i32,
    is_multi_damage: bool,
) {
    let mo = g.mons.get_mut(m);
    if next_move != -1 {
        mo.move_history.push(next_move);
    }
    mo.move_ = Some(EnemyMoveInfo {
        next_move,
        intent,
        base_damage,
        multiplier,
        is_multi_damage,
    });
    // Not Java (`crate::move_dist`): a hypothetical run counts its sets; in a group built
    // under Runic Dome a set outside a roll moves the player's belief about the move.
    if g.probe.on {
        g.probe.note_set();
    } else if g.mons.hidden && !g.probe.rolling {
        crate::move_dist::note_set(g, m);
    }
}

/// `setMove(nextMove, intent, baseDamage)` (:448-450).
pub fn set_move_dmg(g: &mut Game, m: MonRef, next_move: i8, intent: Intent, base_damage: i32) {
    set_move(g, m, next_move, intent, base_damage, 0, false);
}

/// `setMove(moveName, nextMove, intent)` (:456-477). The "set incorrectly" warning for attack
/// intents without damage is display text only.
pub fn set_move_named(g: &mut Game, m: MonRef, next_move: i8, intent: Intent) {
    set_move(g, m, next_move, intent, -1, 0, false);
}

/// `lastMove(move)` (:487-489).
pub fn last_move(g: &Game, m: MonRef, mv: i8) -> bool {
    let h = &g.mons.get(m).move_history;
    h.last() == Some(&mv)
}

/// `lastMoveBefore(move)` (:491-497).
pub fn last_move_before(g: &Game, m: MonRef, mv: i8) -> bool {
    let h = &g.mons.get(m).move_history;
    h.len() >= 2 && h[h.len() - 2] == mv
}

/// `lastTwoMoves(move)` (:499-503).
pub fn last_two_moves(g: &Game, m: MonRef, mv: i8) -> bool {
    let h = &g.mons.get(m).move_history;
    h.len() >= 2 && h[h.len() - 1] == mv && h[h.len() - 2] == mv
}

/// `createIntent()` (:411-433).
pub fn create_intent(g: &mut Game, m: MonRef) {
    let mv = g.mons.get(m).move_.expect("createIntent before setMove");
    {
        let mo = g.mons.get_mut(m);
        mo.intent = mv.intent;
        // intentParticleTimer: cosmetic
        mo.next_move = mv.next_move;
        mo.intent_base_dmg = mv.base_damage;
    }
    if mv.base_damage > -1 {
        let base = g.mons.get(m).intent_base_dmg;
        calculate_damage(g, m, base);
        let mo = g.mons.get_mut(m);
        if mv.is_multi_damage {
            mo.intent_multi_amt = mv.multiplier;
            mo.is_multi_dmg = true;
        } else {
            mo.intent_multi_amt = -1;
            mo.is_multi_dmg = false;
        }
        // Not Java (`MonsterKnow::rolled_seen`): the number of the class's rolled attack is on
        // screen.
        rolled_shown(g, m);
    }
    // intentImg, intentBg, tipIntent, intentAlpha(Target), updateIntentTip: cosmetic
}

/// **Not Java:** whether the game draws monster `mo`'s intent, Runic Dome aside: the monster
/// is neither dying, dead nor escaping, the room is in combat and the player is alive. (What
/// the env's observation asks before it shows an intent, `sts_env::sts::view`'s
/// `displayed_intent`, which calls this: one definition.)
pub fn intent_drawn_but_for_dome(g: &Game, mo: &Monster) -> bool {
    !mo.c.is_dying
        && !mo.c.is_dead
        && !mo.c.is_escaping
        && g.room.phase == RoomPhase::Combat
        && !g.player.c.is_dead
}

/// **Not Java:** whether monster `mo`'s intent is on screen:
/// [`intent_drawn_but_for_dome`], and the player holds no Runic Dome.
pub fn intent_drawn(g: &Game, mo: &Monster) -> bool {
    intent_drawn_but_for_dome(g, mo) && !crate::move_dist::hides_intents(g)
}

/// **Not Java** (`MonsterKnow::rolled_seen`): whether the intent of the class's rolled attack
/// (`r`) is on screen with its number: the intent is drawn ([`intent_drawn`]: a monster that
/// died holding the attack shows nothing, though `applyPowers` still runs for it) and its
/// copies are the held attack's (`createIntent` ran for the held move).
pub(crate) fn rolled_on_screen(g: &Game, mo: &Monster, r: crate::monsters::RolledDamage) -> bool {
    mo.next_move == r.mv && mo.move_.is_some_and(|mv| mv.next_move == r.mv) && intent_drawn(g, mo)
}

/// **Not Java** (`MonsterKnow::rolled_seen`): whether the screen as it stands tells the base
/// damage monster `mo` rolled at construction: its rolled attack's intent is on screen
/// ([`rolled_on_screen`]) and every value of the roll's range would display another number
/// ([`tells_base`]: the player's Intangible shows 1 for all of them, and a rounding can merge
/// two, Weak on a Darkling showing 6 for 8 and for 9). Asked of the range and the public
/// state, never of the amount itself, so the answer is the same whatever was rolled. False
/// for a class that rolls none.
pub(crate) fn rolled_told_by_screen(g: &Game, mo: &Monster) -> bool {
    crate::monsters::rolled_damage(g, mo.id).is_some_and(|r| {
        rolled_on_screen(g, mo, r) && tells_base(r, |v| displayed_damage(g, mo.r, v))
    })
}

/// **Not Java** (`MonsterKnow::rolled_seen`): the intent's number was just computed
/// ([`create_intent`], [`apply_powers`]). If the intent is the class's rolled attack, the player
/// has not seen its base damage and the intent is on screen ([`rolled_on_screen`]: drawn, no
/// Runic Dome; not in a hypothetical run of the script, `crate::move_dist`), the number on
/// screen is a function of an amount a determinized world may have drawn again: a read
/// (`crate::world`), and where the number tells the base ([`rolled_told_by_screen`]), the
/// player has seen it.
fn rolled_shown(g: &mut Game, m: MonRef) {
    let mo = g.mons.get(m);
    if mo.know.rolled_seen || g.probe.on {
        return;
    }
    let Some(r) = crate::monsters::rolled_damage(g, mo.id) else {
        return;
    };
    if !rolled_on_screen(g, mo, r) {
        return;
    }
    crate::world::mark_roll_read(g);
    if rolled_told_by_screen(g, g.mons.get(m)) {
        g.mons.get_mut(m).know.rolled_seen = true;
    }
}

/// Whether `shown` gives every value of the roll's range another number.
pub(crate) fn tells_base(r: crate::monsters::RolledDamage, shown: impl Fn(i32) -> i32) -> bool {
    (r.lo..r.hi).all(|a| (a + 1..=r.hi).all(|b| shown(a) != shown(b)))
}

/// **Not Java**: the `output` that [`apply_powers`] computes now for entry `slot` of the
/// monster's `damage` list if its base were `base` (`DamageInfo.applyPowers` and the back
/// attack's product, as there).
pub(crate) fn output_of(g: &Game, m: MonRef, slot: usize, base: i32) -> DamageInfo {
    let mut info = g.mons.get(m).damage[slot];
    info.base = base;
    damage_info::apply_powers(g, &mut info, Creature::Monster(m), Creature::Player);
    if apply_back_attack(g, m) {
        info.output = (info.output as f32 * 1.5) as i32;
    }
    info
}

/// **Not Java** (`MonsterKnow::rolled_seen`): whether the hit of the class's rolled attack,
/// about to be queued by `takeTurn`, tells the player the base damage. It does when the damage
/// dealt is another number for every value of the roll's range (the entry's `output`, which the
/// `DamageAction` reads, as `applyPowers` computes it now: not under the player's Intangible,
/// which makes it 1), the entry holds that number (`applyPowers` ran since the powers last
/// changed), and the player sees the whole of it: the block lost and the HP lost add up to it
/// unless something flattens the unblocked part, which Buffer (the hit absorbed), Torii (2 to 5
/// become 1) and Tungsten Rod (one less) do; with one of them the hit still tells the base when
/// the player's block takes the whole of it for every value of the range (the block lost is the
/// damage). Asked of the range and the public state, never of the amount. The monster's
/// actions are the only ones queued (a monster takes its turn on an empty queue), and the three
/// classes queue the hit first.
pub(crate) fn rolled_hit_tells(g: &Game, m: MonRef, r: crate::monsters::RolledDamage) -> bool {
    let held = g.mons.get(m).damage[r.slot];
    if output_of(g, m, r.slot, held.base).output != held.output
        || !tells_base(r, |v| output_of(g, m, r.slot, v).output)
    {
        return false;
    }
    let most = output_of(g, m, r.slot, r.hi)
        .output
        .max(output_of(g, m, r.slot, r.lo).output);
    let flattens = has_power(g, Creature::Player, PowerId::Buffer)
        || crate::characters::abstract_player::has_relic(g, RelicId::Torii)
        || crate::characters::abstract_player::has_relic(g, RelicId::TungstenRod);
    !flattens || g.player.c.block >= most
}

/// `calculateDamage(dmg)` (:1149-1184): the intent number.
pub fn calculate_damage(g: &mut Game, m: MonRef, dmg: i32) {
    let d = displayed_damage(g, m, dmg);
    g.mons.get_mut(m).intent_dmg = d;
}

/// The number `calculateDamage(dmg)` (:1149-1184) writes to `intentDmg`, without the write: what
/// a move of base damage `dmg` would display for this monster now (`crate::move_dist`'s outcomes
/// carry base damages). [`calculate_damage`] is this body and the write, so the two cannot
/// drift apart.
pub fn displayed_damage(g: &Game, m: MonRef, dmg: i32) -> i32 {
    let me = Creature::Monster(m);
    let mut tmp = dmg as f32;
    // :1152-1155 Endless DeadlyEnemies: not in scope
    for &p in &g.core(me).powers {
        tmp = powers::at_damage_give(g, p, tmp, DamageType::Normal, None);
    }
    for &p in &g.player.c.powers {
        tmp = powers::at_damage_receive(g, p, tmp, DamageType::Normal, None);
    }
    // :1165 `tmp = AbstractDungeon.player.stance.atDamageReceive(tmp, NORMAL)`, after the
    // powers' give and receive hooks and before the back attack's product (NeutralStance
    // returns its input's bits).
    tmp = crate::stances::at_damage_receive(g.player.stance.id(), tmp, DamageType::Normal);
    // :1166-1168 `tmp = (int)(tmp * 1.5F)`: the float product truncated, then widened back.
    if apply_back_attack(g, m) {
        tmp = (tmp * 1.5) as i32 as f32;
    }
    for &p in &g.core(me).powers {
        tmp = powers::at_damage_final_give(g, p, tmp, DamageType::Normal, None);
    }
    for &p in &g.player.c.powers {
        tmp = powers::at_damage_final_receive(g, p, tmp, DamageType::Normal, None);
    }
    let mut d = jfloor(tmp);
    if d < 0 {
        d = 0;
    }
    d
}

/// `applyPowers()` (:1186-1205). Behind the player (Act 4's Surrounded, [`apply_back_attack`])
/// the monster gets a BackAttackPower on top of the queue, once (`new ApplyPowerAction(this,
/// null, new BackAttackPower(this))`: stack amount = the power's amount, -1), and its damage
/// outputs are `(int)(output * 1.5F)`.
pub fn apply_powers(g: &mut Game, m: MonRef) {
    let me = Creature::Monster(m);
    let apply_back_attack = apply_back_attack(g, m);
    if apply_back_attack && !has_power(g, me, PowerId::BackAttack) {
        // `new BackAttackPower(this)` takes no amount: the constructor ignores the 0.
        let p = back_attack_ctor().call(me, 0);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), None, p, stack);
        add_to_top(g, Action::ApplyPower(a));
    }
    let n = g.mons.get(m).damage.len();
    for i in 0..n {
        let mut info = g.mons.get(m).damage[i];
        damage_info::apply_powers(g, &mut info, me, Creature::Player);
        if apply_back_attack {
            info.output = (info.output as f32 * 1.5) as i32;
        }
        g.mons.get_mut(m).damage[i] = info;
        crate::cme_guard!(n, g.mons.get(m).damage.len(), i + 1);
    }
    if let Some(mv) = g.mons.get(m).move_
        && mv.base_damage > -1
    {
        calculate_damage(g, m, mv.base_damage);
        // Not Java (`MonsterKnow::rolled_seen`): the number on screen was computed again.
        rolled_shown(g, m);
    }
    // intentImg, updateIntentTip: cosmetic
}

/// `applyBackAttack()` (:1207-1213): the player has Surrounded (Spire Shield's, Act 4) and faces
/// away from the monster (`flipHorizontal`: facing left; the positions are `drawX`).
pub fn apply_back_attack(g: &Game, m: MonRef) -> bool {
    let (flip, px) = (g.player.c.flip_horizontal, g.player.c.draw_x);
    let mx = g.mons.get(m).c.draw_x;
    has_power(g, Creature::Player, PowerId::Surrounded) && (flip && px < mx || !flip && px > mx)
}

/// `new BackAttackPower(this)`'s constructor. Core code may not name a power class (the
/// leaf-reference lint, docs/PORTING.md), so the class offers it ([`powers::PowerClass::ctor`]).
fn back_attack_ctor() -> powers::PowerCtor {
    powers::ctor(PowerId::BackAttack).expect("BackAttackPower offers its constructor")
}

/// `removeSurroundedPower()` (:1215-1219): a BackAttackPower comes off, on top of the queue
/// (`new RemoveSpecificPowerAction(this, null, "BackAttack")`).
pub fn remove_surrounded_power(g: &mut Game, m: MonRef) {
    let me = Creature::Monster(m);
    if has_power(g, me, PowerId::BackAttack) {
        let a = RemoveSpecificPowerAction::by_id(Some(me), None, PowerId::BackAttack);
        add_to_top(g, Action::RemoveSpecificPower(a));
    }
}

/// `heal(healAmount)` (:384-401): the monster override.
pub fn heal(g: &mut Game, m: MonRef, mut heal_amount: i32) {
    let me = Creature::Monster(m);
    if !g.core(me).is_dying {
        let mut i = 0;
        while i < g.core(me).powers.len() {
            let cme_len = g.core(me).powers.len();
            let p = g.core(me).powers[i];
            heal_amount = powers::on_heal(g, p, heal_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.core(me).powers.len(), i);
        }
        let c = g.core_mut(me);
        c.hp += heal_amount;
        if c.hp > c.max_hp {
            c.hp = c.max_hp;
        }
    }
}

/// `damage(DamageInfo info)` (:613-717).
pub fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
    let me = Creature::Monster(m);
    if info.output > 0 && has_power(g, me, PowerId::IntangiblePlayer) {
        info.output = 1;
    }
    let mut damage_amount = info.output;
    if !g.core(me).is_dying && !g.core(me).is_escaping {
        if damage_amount < 0 {
            damage_amount = 0;
        }
        // hadBlock, weakenedToZero: feed cosmetic effects only
        damage_amount = creature::decrement_block(g, me, info, damage_amount);
        if info.owner == Some(Creature::Player) {
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                damage_amount = relics::on_attack_to_change_damage(g, i, info, damage_amount);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
        }
        if let Some(owner) = info.owner {
            let mut i = 0;
            while i < g.core(owner).powers.len() {
                let cme_len = g.core(owner).powers.len();
                let p = g.core(owner).powers[i];
                damage_amount = powers::on_attack_to_change_damage(g, p, info, damage_amount);
                i += 1;
                crate::cme_guard!(cme_len, g.core(owner).powers.len(), i);
            }
        }
        let mut i = 0;
        while i < g.core(me).powers.len() {
            let cme_len = g.core(me).powers.len();
            let p = g.core(me).powers[i];
            damage_amount = powers::on_attacked_to_change_damage(g, p, info, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.core(me).powers.len(), i);
        }
        if info.owner == Some(Creature::Player) {
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_attack(g, i, info, damage_amount);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
        }
        let mut i = 0;
        while i < g.core(me).powers.len() {
            let cme_len = g.core(me).powers.len();
            let p = g.core(me).powers[i];
            powers::was_hp_lost(g, p, info, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.core(me).powers.len(), i);
        }
        if let Some(owner) = info.owner {
            let mut i = 0;
            while i < g.core(owner).powers.len() {
                let cme_len = g.core(owner).powers.len();
                let p = g.core(owner).powers[i];
                powers::on_attack(g, p, info, damage_amount, me);
                i += 1;
                crate::cme_guard!(cme_len, g.core(owner).powers.len(), i);
            }
        }
        let mut i = 0;
        while i < g.core(me).powers.len() {
            let cme_len = g.core(me).powers.len();
            let p = g.core(me).powers[i];
            damage_amount = powers::on_attacked(g, p, info, damage_amount);
            i += 1;
            crate::cme_guard!(cme_len, g.core(me).powers.len(), i);
        }
        {
            let c = g.core_mut(me);
            c.last_damage_taken = damage_amount.min(c.hp);
        }
        let probably_instant_kill = g.core(me).hp == 0;
        if damage_amount > 0 {
            // useStaggerAnimation, overkill flag, StrikeEffect: cosmetic
            // Not Java (`MonsterKnow::hits`, the preview's counters): a hit that cost HP.
            let kind = crate::game::damage_kind(info.ty);
            let hits = &mut g.mons.get_mut(m).know.hits[kind];
            *hits = hits.saturating_add(1);
            let c = g.core_mut(me);
            c.hp -= damage_amount;
            if c.hp < 0 {
                c.hp = 0;
            }
            // healthBarUpdatedEvent: cosmetic
        } else {
            let _ = probably_instant_kill; // BlockedWordEffect / StrikeEffect: cosmetic
        }
        if g.core(me).hp <= 0 {
            crate::monsters::die(g, m);
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clean_card_queue(g);
                // DeckPoofEffect x2: cosmetic
                crate::ui::overlay_menu::hide_combat_panels(g);
            }
            if g.core(me).block > 0 {
                creature::lose_block_all(g, me);
                // HbBlockBrokenEffect: cosmetic
            }
        }
    }
}

/// `die(triggerRelics)` (:1093-1130). The death timer is not modelled: a death is pending while
/// `isDying && !isDead` and finalises at a release point (R-DEATH, DESIGN §4.8).
pub fn die(g: &mut Game, m: MonRef, trigger_relics: bool) {
    let me = Creature::Monster(m);
    if !g.core(me).is_dying {
        g.core_mut(me).is_dying = true;
        if g.core(me).hp <= 0 && trigger_relics {
            let mut i = 0;
            while i < g.core(me).powers.len() {
                let cme_len = g.core(me).powers.len();
                let p = g.core(me).powers[i];
                powers::on_death(g, p);
                i += 1;
                crate::cme_guard!(cme_len, g.core(me).powers.len(), i);
            }
        }
        if trigger_relics {
            let mut i = 0;
            while i < g.player.relics.len() {
                let cme_len = g.player.relics.len();
                relics::on_monster_death(g, i, m);
                i += 1;
                crate::cme_guard!(cme_len, g.player.relics.len(), i);
            }
        }
        if !monster_group::are_monsters_basically_dead(g) {
            cov!(g, Cov::GroupDeathMidFight);
        }
        if monster_group::are_monsters_basically_dead(g) {
            // Not Java: the free-kill detector's kill point (`crate::free_kill`), in its clones.
            if g.fk.on {
                crate::free_kill::note_kill(g);
            }
            end_turn_button::disable(g);
            // A for-each over limbo: the body changes only the effect list.
            let mut i = 0;
            while i < g.player.limbo.len() {
                let cme_len = g.player.limbo.len();
                let c = g.player.limbo[i];
                vfx::add_to_effect_list(g, Effect::ExhaustCard { c });
                i += 1;
                crate::cme_guard!(cme_len, g.player.limbo.len(), i);
            }
            g.player.limbo.clear();
        }
        let c = g.core_mut(me);
        if c.hp < 0 {
            c.hp = 0;
        }
        // deathTimer += 1 (FAST_MODE): replaced by the pending flag; StatsScreen: not modelled
    }
}

/// `onBossVictoryLogic()` (:1232-1260), which the bosses (and the slimes Slime Boss splits into)
/// call from `die()` in a `MonsterRoomBoss` once the group is basically dead. Nothing in it is a
/// combat's logic state: `deathTimer += 0.7F` (FAST_MODE) is the death timer R-DEATH replaces;
/// `AbstractDungeon.bossCount++` (with `room.event == null`) is read only by the next run's Neow
/// (the profile's `_SPIRITS`); the stats, achievements (`YOU_ARE_NOTHING`, `PERFECT`,
/// `CardCrawlGame.perfect`), ambiance, music and stinger are profile, display and audio; the
/// blights' `onBossDefeat` has no blight to call (Endless only).
pub fn on_boss_victory_logic(_g: &mut Game, _m: MonRef) {}

/// `escape()` (:1083-1087): the escape timer is not modelled (R-ESCAPE).
pub fn escape(g: &mut Game, m: MonRef) {
    g.mons.get_mut(m).c.is_escaping = true;
    // Not Java: the free-kill detector's kill point when the last monster flees (a leader's
    // minions; `crate::free_kill`), in its clones.
    if g.fk.on && monster_group::are_monsters_basically_dead(g) {
        crate::free_kill::note_kill(g);
    }
}

/// The code `updateDeathAnimation` and `updateEscapeAnimation` run once their timer is
/// negative (:1031-1039, 1068-1073), which R-DEATH/R-ESCAPE run at every release point for every
/// dying or escaping monster, in list order.
pub fn finalize_pending(g: &mut Game, m: MonRef) {
    if g.mons.get(m).c.is_dying {
        g.mons.get_mut(m).c.is_dead = true;
        if monster_group::are_monsters_dead(g) && !g.room.is_battle_over && !g.room.cannot_lose {
            crate::rooms::abstract_room::end_battle(g);
        }
        // dispose(): assets only
        g.mons.get_mut(m).c.powers.clear();
    }
    if g.mons.get(m).c.is_escaping {
        g.mons.get_mut(m).escaped = true;
        if monster_group::are_monsters_dead(g) && !g.room.is_battle_over && !g.room.cannot_lose {
            crate::rooms::abstract_room::end_battle(g);
        }
    }
}
