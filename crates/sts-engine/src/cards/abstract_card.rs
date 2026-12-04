//! Java: com/megacrit/cardcrawl/cards/AbstractCard.java — the base-class methods, the class
//! trait ([`CardClass`]: one method per overridable method, whose default is the ported base
//! body, DESIGN §3.1) and one dispatcher per method. The card classes override only what they
//! override in Java ([`super::red`], [`super::status`]).
//!
//! **Adding a class** is its file (`impl CardClass for …`), its `pub mod` line in its
//! directory's `mod.rs` and its line in [`card_classes!`]'s list below; the list derives
//! everything else ([`is_implemented`], every dispatcher's arm, the class's entry in
//! `canonical_fields.json`).

use crate::actions::Action;
use crate::actions::common::exhaust_specific_card_action::ExhaustSpecificCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::ClassInfo;
use crate::cards::card_group::Pile;
use crate::cards::{
    Card, CardRef, IdGen, blue, colorless, curses, green, option_cards, purple, red, status,
    temp_cards,
};
use crate::characters::abstract_player::Player;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::cards::flag;
use crate::generated::enums::{CardColor, CardTarget, CardType, RoomPhase};
use crate::generated::ids::{CardId, PowerId, RelicId, StanceId};
use crate::monsters::{MonRef, monster_group};
use crate::num::jfloor;
use crate::powers;
use crate::relics;

/// `new <Card>()`: the constructor, which is also the common `makeCopy()` override
/// (`return new <Card>();`, the default of [`CardClass::make_copy`]; call [`make_copy_in`] where
/// Java calls `makeCopy()` on an instance). The constructor's values come from the jar dump of
/// the constructed card (`CardDef::base`): `block` is the constructed value (-1 unless the
/// constructor assigns it: Vigilance, Halt, Prostrate), `damage` stays -1 and `magicNumber`
/// follows `baseMagicNumber`, as the in-scope constructors that set one write
/// (`this.magicNumber = this.baseMagicNumber`); gen-data checks the last two against the dump.
pub fn make_copy(id: CardId, ids: &mut IdGen) -> Card {
    let d = id.def();
    let b = &d.base;
    Card {
        id,
        uid: ids.uid(),
        uuid: ids.uuid(),
        upgraded: b.has_flag(flag::UPGRADED),
        times_upgraded: b.times_upgraded,
        misc: b.misc,
        cost: b.cost,
        cost_for_turn: b.cost,
        is_cost_modified: false,
        is_cost_modified_for_turn: false,
        free_to_play_once: b.has_flag(flag::FREE_TO_PLAY_ONCE),
        energy_on_use: 0,
        ignore_energy_on_use: b.has_flag(flag::IGNORE_ENERGY_ON_USE),
        base_damage: b.base_damage,
        damage: -1,
        is_damage_modified: false,
        base_block: b.base_block,
        block: b.block,
        is_block_modified: false,
        base_magic: b.base_magic_number,
        magic: b.base_magic_number,
        is_magic_modified: false,
        base_heal: b.base_heal,
        heal: -1,
        base_draw: b.base_draw,
        draw: -1,
        base_discard: b.base_discard,
        discard: -1,
        multi_damage: None,
        is_multi_damage: b.has_flag(flag::MULTI_DAMAGE),
        damage_type: b.damage_type,
        damage_type_for_turn: b.damage_type,
        target: b.target,
        exhaust: b.has_flag(flag::EXHAUST),
        exhaust_on_use_once: b.has_flag(flag::EXHAUST_ON_USE_ONCE),
        exhaust_on_fire: b.has_flag(flag::EXHAUST_ON_FIRE),
        is_ethereal: b.has_flag(flag::ETHEREAL),
        retain: b.has_flag(flag::RETAIN),
        self_retain: b.has_flag(flag::SELF_RETAIN),
        is_innate: b.has_flag(flag::INNATE),
        purge_on_use: b.has_flag(flag::PURGE_ON_USE),
        dont_trigger_on_use: b.has_flag(flag::DONT_TRIGGER_ON_USE_CARD),
        is_in_autoplay: false,
        return_to_hand: b.has_flag(flag::RETURN_TO_HAND),
        shuffle_back: b.has_flag(flag::SHUFFLE_BACK_INTO_DRAW_PILE),
        in_bottle_flame: false,
        in_bottle_lightning: false,
        in_bottle_tornado: false,
        upgraded_cost: false,
        upgraded_damage: false,
        upgraded_block: false,
        upgraded_magic: false,
    }
}

/// `makeStatEquivalentCopy()` (:839-865), the base body, with `p` as `AbstractDungeon.player`
/// for the class's `makeCopy()`. Call [`make_stat_equivalent_copy_in`], the dispatcher, where Java
/// calls `makeStatEquivalentCopy()` on a card (Expunger overrides it).
pub fn make_stat_equivalent_copy_base(p: &Player, src: &Card, ids: &mut IdGen) -> Card {
    let mut card = make_copy_of_detached(p, src, ids);
    for _ in 0..src.times_upgraded {
        upgrade(&mut card);
    }
    // name: display
    card.target = src.target;
    card.upgraded = src.upgraded;
    card.times_upgraded = src.times_upgraded;
    card.base_damage = src.base_damage;
    card.base_block = src.base_block;
    card.base_magic = src.base_magic;
    card.cost = src.cost;
    card.cost_for_turn = src.cost_for_turn;
    card.is_cost_modified = src.is_cost_modified;
    card.is_cost_modified_for_turn = src.is_cost_modified_for_turn;
    card.in_bottle_lightning = src.in_bottle_lightning;
    card.in_bottle_flame = src.in_bottle_flame;
    card.in_bottle_tornado = src.in_bottle_tornado;
    // isSeen, isLocked: collection UI
    card.misc = src.misc;
    card.free_to_play_once = src.free_to_play_once;
    card
}

/// `src.makeStatEquivalentCopy()` (:839-865) of a card of the game (the arena's or the master
/// deck's, or a value the caller holds): the class's [`CardClass::on_make_copy`] on the source
/// first (its `makeCopy()`'s write to its receiver: Eviscerate's), then
/// [`make_stat_equivalent_copy_detached`] of the source as it now is. For a class that does not override
/// the hook (every Ironclad class) this is `make_stat_equivalent_copy` of the source.
pub fn make_stat_equivalent_copy_in(g: &mut Game, at: CardAt<'_>) -> Card {
    let src = on_make_copy_at(g, at);
    make_stat_equivalent_copy_detached(&g.player, &src, &mut g.ids)
}

/// `src.makeSameInstanceOf()` (:833-837) of a card of the game: as
/// [`make_stat_equivalent_copy_in`], with the source's `uuid`.
pub fn make_same_instance_of_in(g: &mut Game, at: CardAt<'_>) -> Card {
    let src = on_make_copy_at(g, at);
    make_same_instance_of_detached(&g.player, &src, &mut g.ids)
}

/// [`CardClass::on_make_copy`] on the card at `at`, written back where it lives; returns the
/// source as it now is (a value: the copy reads only its fields).
fn on_make_copy_at(g: &mut Game, at: CardAt<'_>) -> Card {
    match at {
        CardAt::Arena(c) => {
            let mut s = g.cards[c].clone();
            on_make_copy(g, &mut s);
            g.cards[c] = s.clone();
            s
        }
        CardAt::Master(i) => {
            let mut s = g.player.master_deck[i].clone();
            on_make_copy(g, &mut s);
            g.player.master_deck[i] = s.clone();
            s
        }
        CardAt::Value(card) => {
            on_make_copy(g, card);
            card.clone()
        }
    }
}

/// `src.makeCopy()` of a card of the game: the class's `makeCopy()` write to its receiver
/// ([`CardClass::on_make_copy`]) first, then the copy and the new card's
/// [`CardClass::on_construct`] (Necronomicurse's copy of itself, the events' copies, Calling
/// Bell's).
pub fn make_copy_in(g: &mut Game, at: CardAt<'_>) -> Card {
    let src = on_make_copy_at(g, at);
    let mut c = make_copy_of_detached(&g.player, &src, &mut g.ids);
    on_construct(g, &mut c);
    c
}

/// `new <Card>()` with the game: the jar dump's values ([`make_copy`]) and the class's
/// [`CardClass::on_construct`] (Shiv's Accuracy, ForceField's costs).
pub fn new_card(g: &mut Game, id: CardId) -> Card {
    let mut c = make_copy(id, &mut g.ids);
    on_construct(g, &mut c);
    c
}

/// `makeSameInstanceOf()` (:833-837) of a card no game holds: a stat-equivalent copy with the same
/// `uuid`, without the construction hooks. A copy of a card of the game is
/// [`make_same_instance_of_in`].
pub fn make_same_instance_of_detached(p: &Player, src: &Card, ids: &mut IdGen) -> Card {
    let mut card = make_stat_equivalent_copy_detached(p, src, ids);
    card.uuid = src.uuid;
    card
}

/// `canUpgrade()` (:691-697), the base body: curses and statuses never, the rest while not
/// upgraded. Call [`can_upgrade`], the dispatcher, where Java calls `canUpgrade()` (Searing Blow
/// overrides it).
pub fn can_upgrade_base(card: &Card) -> bool {
    match card.card_type() {
        CardType::Curse | CardType::Status => false,
        _ => !card.upgraded,
    }
}

/// `upgradeDamage(amount)` (:722-725). `baseDamage += amount` is Java int arithmetic: Searing
/// Blow's repeated upgrades wrap it (`upgradeDamage(4 + timesUpgraded)`).
pub fn upgrade_damage(card: &mut Card, amount: i32) {
    card.base_damage = card.base_damage.wrapping_add(amount);
    card.upgraded_damage = true;
}

/// `upgradeBlock(amount)` (:727-730).
pub fn upgrade_block(card: &mut Card, amount: i32) {
    card.base_block += amount;
    card.upgraded_block = true;
}

/// `upgradeMagicNumber(amount)` (:732-736).
pub fn upgrade_magic_number(card: &mut Card, amount: i32) {
    card.base_magic += amount;
    card.magic = card.base_magic;
    card.upgraded_magic = true;
}

/// `upgradeName()` (:738-743).
pub fn upgrade_name(card: &mut Card) {
    card.times_upgraded += 1;
    card.upgraded = true;
    // name += "+", initializeTitle: display
}

/// The card's `name` (`AbstractCard.name`), as UTF-16 code units (Java's `String`), derived
/// instead of stored: the constructor's `cardStrings.NAME` (the jar's, under the profile's
/// language: [`crate::generated::cards::CardDef::name`]) followed by what the upgrades appended.
/// `upgradeName()` appends "+" and adds 1 to `timesUpgraded` (:738-743), so a card holds one "+"
/// per upgrade; Searing Blow's `upgrade()` writes `NAME + "+" + timesUpgraded` instead
/// (J:cards/red/SearingBlow.java:52); an `upgrade()` that calls neither (curses, statuses, option
/// cards) leaves both. `makeStatEquivalentCopy` copies `name` with `timesUpgraded` (:846, :849),
/// so the rule holds for copies; gen-data checks it against the jar on one upgrade of every card.
/// Not Java: the derived form adds no state to [`Card`] (`renderUpgradePreview`'s temporary name,
/// :1100-1109, is display). The one place it differs from the Java field: `new SearingBlow(n)`
/// sets `timesUpgraded` without the name (J:cards/red/SearingBlow.java:35), so a bare `makeCopy()`
/// of an upgraded Searing Blow is named "Searing Blow" until `makeStatEquivalentCopy` writes the
/// name (:846), where this derives "+n"; every gameplay `makeCopy()` of the jar is on a library or
/// pool card (unupgraded), so no sort meets such a card (review note 9).
pub fn name_units(card: &Card) -> impl Iterator<Item = u16> {
    let t = card.times_upgraded.max(0) as u32;
    let searing = card.id == CardId::SearingBlow && t > 0;
    // Searing Blow's `timesUpgraded` in decimal (Java's `String + int`), most significant first.
    let mut digits = [0u16; 10];
    let mut n = 0;
    if searing {
        let mut v = t;
        loop {
            digits[n] = u16::from(b'0') + (v % 10) as u16;
            n += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        digits[..n].reverse();
    }
    let plus = if searing { 1 } else { t as usize };
    card.def()
        .name
        .encode_utf16()
        .chain(std::iter::repeat_n(u16::from(b'+'), plus))
        .chain(digits.into_iter().take(n))
}

/// `c1.name.compareTo(c2.name)` (`CardGroup.CardNameComparator`, J:cards/CardGroup.java:1213-1215):
/// `String.compareTo`, lexicographic over UTF-16 code units, a proper prefix first. Only the sign
/// matters to the sort.
pub fn compare_names(a: &Card, b: &Card) -> std::cmp::Ordering {
    name_units(a).cmp(name_units(b))
}

/// `upgradeBaseCost(newBaseCost)` (:745-757).
pub fn upgrade_base_cost(card: &mut Card, new_base_cost: i32) {
    let diff = card.cost_for_turn - card.cost;
    card.cost = new_base_cost;
    if card.cost_for_turn > 0 {
        card.cost_for_turn = card.cost + diff;
    }
    if card.cost_for_turn < 0 {
        card.cost_for_turn = 0;
    }
    card.upgraded_cost = true;
}

/// `setCostForTurn(amt)` (:2484-2495).
pub fn set_cost_for_turn(card: &mut Card, amt: i32) {
    if card.cost_for_turn >= 0 {
        card.cost_for_turn = amt;
        if card.cost_for_turn < 0 {
            card.cost_for_turn = 0;
        }
        if card.cost_for_turn != card.cost {
            card.is_cost_modified_for_turn = true;
        }
    }
}

/// `modifyCostForCombat(amt)` (:2497-2520).
pub fn modify_cost_for_combat(card: &mut Card, amt: i32) {
    if card.cost_for_turn > 0 {
        card.cost_for_turn += amt;
        if card.cost_for_turn < 0 {
            card.cost_for_turn = 0;
        }
        if card.cost != card.cost_for_turn {
            card.is_cost_modified = true;
        }
        card.cost = card.cost_for_turn;
    } else if card.cost >= 0 {
        card.cost += amt;
        if card.cost < 0 {
            card.cost = 0;
        }
        card.cost_for_turn = 0;
        if card.cost != card.cost_for_turn {
            card.is_cost_modified = true;
        }
    }
}

/// `resetAttributes()` (:2522-2532).
pub fn reset_attributes(card: &mut Card) {
    card.block = card.base_block;
    card.is_block_modified = false;
    card.damage = card.base_damage;
    card.is_damage_modified = false;
    card.magic = card.base_magic;
    card.is_magic_modified = false;
    card.damage_type_for_turn = card.damage_type;
    card.cost_for_turn = card.cost;
    card.is_cost_modified_for_turn = false;
}

/// `clearPowers()` (:3076-3079).
pub fn clear_powers(card: &mut Card) {
    reset_attributes(card);
    card.is_damage_modified = false;
}

/// `updateCost(amt)` (:2461-2482): curses (Pride aside) and statuses (Slimed aside) keep their
/// cost ("cannot have their costs modified", logged); otherwise `cost += amt` floored at 0 and,
/// when it changed, `isCostModified` and `costForTurn` keeping its difference to `cost`
/// (floored at 0). ForceField's and Masterful Stab's; Blood for Blood keeps its own copy.
pub fn update_cost(card: &mut Card, amt: i32) {
    let def = card.def();
    if (def.color != CardColor::Curse || card.id == CardId::Pride)
        && (def.card_type != CardType::Status || card.id == CardId::Slimed)
    {
        let mut tmp_cost = card.cost;
        let diff = card.cost - card.cost_for_turn;
        tmp_cost += amt;
        if tmp_cost < 0 {
            tmp_cost = 0;
        }
        if tmp_cost != card.cost {
            card.is_cost_modified = true;
            card.cost = tmp_cost;
            card.cost_for_turn = card.cost - diff;
            if card.cost_for_turn < 0 {
                card.cost_for_turn = 0;
            }
        }
    }
}

/// `freeToPlay()` (:2542-2550): `freeToPlayOnce`, or in COMBAT with the player holding
/// `FreeAttackPower` (the Watcher's Swivel) an attack. `player != null && currMapNode != null`
/// holds wherever a card is asked.
pub fn free_to_play(g: &Game, c: CardRef) -> bool {
    g.cards[c].free_to_play_once
        || g.room.phase == RoomPhase::Combat
            && has_power(g, Creature::Player, PowerId::FreeAttackPower)
            && g.cards[c].card_type() == CardType::Attack
}

/// `cardPlayable(m)` (:870-878). `cantUseMessage` is display text.
pub fn card_playable(g: &Game, c: CardRef, m: Option<MonRef>) -> bool {
    let t = g.cards[c].target;
    let dying = m.is_some_and(|m| g.mons.get(m).c.is_dying);
    (t != CardTarget::Enemy && t != CardTarget::SelfAndEnemy || m.is_none() || !dying)
        && !monster_group::are_monsters_basically_dead(g)
}

/// `hasEnoughEnergy()` (:880-922).
pub fn has_enough_energy(g: &Game, c: CardRef) -> bool {
    if g.am.turn_has_ended {
        return false;
    }
    for &p in &g.player.c.powers {
        if !powers::can_play_card(g, p, c) {
            return false;
        }
    }
    if has_power(g, Creature::Player, PowerId::Entangled)
        && g.cards[c].card_type() == CardType::Attack
    {
        return false;
    }
    for i in 0..g.player.relics.len() {
        if !relics::can_play(g, i, c) {
            return false;
        }
    }
    // blights: none
    for &h in &g.player.hand {
        if !can_play(g, h, c) {
            return false;
        }
    }
    let card = &g.cards[c];
    !(g.player.energy < card.cost_for_turn && !free_to_play(g, c) && !card.is_in_autoplay)
}

/// `canUse(p, m)` (:945-953), the base body. The two `false` arms are kept apart as Java writes
/// them.
#[allow(clippy::if_same_then_else)]
pub fn can_use_base(g: &Game, c: CardRef, m: Option<MonRef>) -> bool {
    let card = &g.cards[c];
    let ty = card.card_type();
    if ty == CardType::Status
        && card.cost_for_turn < -1
        && !crate::characters::abstract_player::has_relic(g, RelicId::MedicalKit)
    {
        false
    } else if ty == CardType::Curse
        && card.cost_for_turn < -1
        && !crate::characters::abstract_player::has_relic(g, RelicId::BlueCandle)
    {
        false
    } else {
        card_playable(g, c, m) && has_enough_energy(g, c)
    }
}

/// `applyPowersToBlock()` (:2818-2839).
pub fn apply_powers_to_block(g: &mut Game, c: CardRef) {
    g.cards[c].is_block_modified = false;
    let mut tmp = g.cards[c].base_block as f32;
    for &p in &g.player.c.powers {
        tmp = powers::modify_block(g, p, tmp, c);
    }
    for &p in &g.player.c.powers {
        tmp = powers::modify_block_last(g, p, tmp);
    }
    let card = &mut g.cards[c];
    if card.base_block != jfloor(tmp) {
        card.is_block_modified = true;
    }
    if tmp < 0.0 {
        tmp = 0.0;
    }
    card.block = jfloor(tmp);
}

/// The single-target damage branch shared by `applyPowers` (no monster) and
/// `calculateCardDamage(mo)`.
fn single_damage(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
    let base = g.cards[c].base_damage;
    let dt = g.cards[c].damage_type_for_turn;
    let mut modified = false;
    let mut tmp = base as f32;
    for i in 0..g.player.relics.len() {
        tmp = relics::at_damage_modify(g, i, tmp, c);
        if base != tmp as i32 {
            modified = true;
        }
    }
    for &p in &g.player.c.powers {
        tmp = powers::at_damage_give(g, p, tmp, dt, Some(c));
    }
    // :2748, :2863 `tmp = player.stance.atDamageGive(tmp, this.damageTypeForTurn, this)`
    // (NeutralStance returns its input's bits).
    tmp = crate::stances::at_damage_give(g.player.stance.id(), tmp, dt, Some(c));
    if base != tmp as i32 {
        modified = true;
    }
    if let Some(mo) = mo {
        for &p in &g.mons.get(mo).c.powers {
            tmp = powers::at_damage_receive(g, p, tmp, dt, Some(c));
        }
    }
    for &p in &g.player.c.powers {
        tmp = powers::at_damage_final_give(g, p, tmp, dt, Some(c));
    }
    if let Some(mo) = mo {
        for &p in &g.mons.get(mo).c.powers {
            tmp = powers::at_damage_final_receive(g, p, tmp, dt, Some(c));
        }
    }
    if tmp < 0.0 {
        tmp = 0.0;
    }
    if base != jfloor(tmp) {
        modified = true;
    }
    let card = &mut g.cards[c];
    if modified {
        card.is_damage_modified = true;
    }
    card.damage = jfloor(tmp);
}

/// The multi-damage branch (:2766-2815 without, :2889-2954 with the monsters' receive hooks).
fn multi_damage(g: &mut Game, c: CardRef, with_monster_powers: bool) {
    let base = g.cards[c].base_damage;
    let dt = g.cards[c].damage_type_for_turn;
    let n = g.mons.list.len();
    // `float[] tmp = new float[m.size()]`: the reusable scratch buffer (taken out while the hooks
    // run, put back at the end).
    let mut tmp = std::mem::take(&mut g.scratch.floats);
    tmp.clear();
    tmp.resize(n, base as f32);
    let mut modified = false;
    for t in tmp.iter_mut() {
        for i in 0..g.player.relics.len() {
            *t = relics::at_damage_modify(g, i, *t, c);
            if base != *t as i32 {
                modified = true;
            }
        }
        for &p in &g.player.c.powers {
            *t = powers::at_damage_give(g, p, *t, dt, Some(c));
        }
        // :2786, :2909 `tmp[i] = player.stance.atDamageGive(tmp[i], this.damageTypeForTurn, this)`
        *t = crate::stances::at_damage_give(g.player.stance.id(), *t, dt, Some(c));
        if base != *t as i32 {
            modified = true;
        }
    }
    if with_monster_powers {
        for (i, t) in tmp.iter_mut().enumerate() {
            let m = &g.mons.list[i];
            for &p in &m.c.powers {
                if !m.c.is_dying && !m.c.is_escaping {
                    *t = powers::at_damage_receive(g, p, *t, dt, Some(c));
                }
            }
        }
    }
    for t in tmp.iter_mut() {
        for &p in &g.player.c.powers {
            *t = powers::at_damage_final_give(g, p, *t, dt, Some(c));
        }
    }
    if with_monster_powers {
        for (i, t) in tmp.iter_mut().enumerate() {
            let m = &g.mons.list[i];
            for &p in &m.c.powers {
                if !m.c.is_dying && !m.c.is_escaping {
                    *t = powers::at_damage_final_receive(g, p, *t, dt, Some(c));
                }
            }
        }
    }
    for t in tmp.iter_mut() {
        if *t < 0.0 {
            *t = 0.0;
        }
    }
    // `multiDamage = new int[tmp.length]`: the card's own array is rewritten when its length is
    // unchanged (no one else holds it, `crate::damage_arrays`).
    let md = g.damage_arrays.card_array(g.cards[c].multi_damage, n);
    let out = g.damage_arrays.get_mut(md);
    for (i, &t) in tmp.iter().enumerate() {
        // `applyPowers` compares `(int)tmp[i]`, `calculateCardDamage` `MathUtils.floor(tmp[i])`.
        let differs = if with_monster_powers {
            base != jfloor(t)
        } else {
            base != t as i32
        };
        if differs {
            modified = true;
        }
        out[i] = jfloor(t);
    }
    let first = out[0];
    tmp.clear();
    g.scratch.floats = tmp;
    let card = &mut g.cards[c];
    card.multi_damage = Some(md);
    if modified {
        card.is_damage_modified = true;
    }
    card.damage = first;
}

/// `applyPowers()` (:2730-2816), the base body.
pub fn apply_powers_base(g: &mut Game, c: CardRef) {
    apply_powers_to_block(g, c);
    g.cards[c].is_damage_modified = false;
    if !g.cards[c].is_multi_damage {
        single_damage(g, c, None);
    } else {
        multi_damage(g, c, false);
    }
}

/// `calculateCardDamage(mo)` (:2845-2955), the base body. Note that a null `mo` on a card
/// without `isMultiDamage` takes the multi-damage branch (Defend's `useCard` does this), which
/// creates `multiDamage` and sets `damage` to its first entry.
pub fn calculate_card_damage_base(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
    apply_powers_to_block(g, c);
    g.cards[c].is_damage_modified = false;
    if !g.cards[c].is_multi_damage && mo.is_some() {
        single_damage(g, c, mo);
    } else {
        multi_damage(g, c, true);
    }
}

/// `triggerOnEndOfPlayerTurn()` (:2682-2686), the base body: ethereal cards exhaust themselves.
/// `DiscardAtEndOfTurnAction` calls it left to right (R-ETHEREAL), so the exhausts, each on top,
/// run right to left, before the end-of-turn discards.
pub fn trigger_on_end_of_player_turn_base(g: &mut Game, c: CardRef) {
    if g.cards[c].is_ethereal {
        let a = ExhaustSpecificCardAction::new(c, Pile::Hand);
        add_to_top(g, Action::ExhaustSpecificCard(a));
    }
}

/// Implemented by [`card_classes!`] for the classes of its list, so a class file without its
/// line there does not compile.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not in the list of `card_classes!`",
    label = "add `CardId::… => module::{Self}` to the list in cards/abstract_card.rs",
    note = "registering a class is its `pub mod` line and its line in the family's list"
)]
pub trait Registered {}

/// One card class: `AbstractCard`'s overridable methods that have a ported call site. Each
/// default is the base body; a class overrides what its Java class overrides (`use` and
/// `upgrade` are abstract). The constructor's values come from the jar dump (`CardDef`,
/// [`make_copy`]); private helpers are free functions of the class's module.
pub trait CardClass: Registered {
    /// Content registration: whether the class and everything it creates (powers, cards,
    /// actions) is ported. Specs and masks refuse content whose class is not.
    const PORTED: bool;

    /// `use(p, m)`.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>);

    /// `upgrade()`.
    fn upgrade(card: &mut Card);

    /// `canUpgrade()` (:691-697).
    fn can_upgrade(card: &Card) -> bool {
        can_upgrade_base(card)
    }

    /// `makeCopy()` on `src`, an instance of this class, with `p` as `AbstractDungeon.player`.
    /// Abstract in Java and overridden by every class; the default is the common override
    /// `return new <Card>();` ([`make_copy`]). A class whose override does more (Blood for Blood's
    /// `updateCost(-damagedThisCombat)`, Searing Blow's `new SearingBlow(this.timesUpgraded)`)
    /// overrides this.
    fn make_copy(_p: &Player, src: &Card, ids: &mut IdGen) -> Card {
        self::make_copy(src.id, ids)
    }

    // The scaffold copies a hook's signature into a stub that imports only its family's own
    // names, and its parameter rewrite mangles a `path::` (tools/scaffold/scaffold.py
    // `undoc_params`): the type's path is spelled out with spaces, which survive both and which
    // `cargo fmt` closes in the stub. Hence `rustfmt::skip` here.
    #[rustfmt::skip]
    /// `makeStatEquivalentCopy()` (:839-865) on `src`, an instance of this class, with `p` as
    /// `AbstractDungeon.player`: a new card object (not yet in the arena).
    fn make_stat_equivalent_copy(p: &crate :: characters :: abstract_player :: Player, src: &Card, ids: &mut crate :: cards :: IdGen) -> Card {
        make_stat_equivalent_copy_base(p, src, ids)
    }

    /// The constructor's reads of the game, on the new card `card` (not yet in the arena) right
    /// after the jar dump's values: ForceField's `configureCostsOnNewCard` (the powers played this
    /// combat, J:cards/blue/ForceField.java:28-39) and Shiv's Accuracy
    /// (J:cards/tempCards/Shiv.java:30-34). Java does them inside `new <Card>()`; core runs this
    /// hook wherever it makes a card of any class through `makeCopy()` on a library or pool
    /// instance (`helpers::card_library::get_card_make_copy_in`), and a leaf that writes
    /// `new <Card>()` calls [`new_card`]. A stat-equivalent copy overwrites every field the two
    /// write (`baseDamage`, `cost`, `costForTurn`, `isCostModified`, :847-855), so it does not run
    /// it. No Ironclad class overrides it (S10's construction hook; its evidence file).
    fn on_construct(_g: &Game, _card: &mut Card) {}

    /// What the class's `makeCopy()` writes to its receiver `src` besides making the copy:
    /// Eviscerate's `setCostForTurn(cost - totalDiscardedThisTurn)` in COMBAT
    /// (J:cards/green/Eviscerate.java:67-74). Core runs it on the source of every stat-equivalent
    /// copy of a game card ([`make_stat_equivalent_copy_in`], [`make_same_instance_of_in`]), before
    /// the copy's field copies read the source, as Java's do (the new card the constructor builds
    /// reads nothing of the source). No Ironclad class overrides it.
    fn on_make_copy(_g: &Game, _src: &mut Card) {}

    /// `switchedStance()` (:930-931), from `AbstractPlayer.switchedStance` for the cards of the
    /// hand, the discard pile and the draw pile (J:characters/AbstractPlayer.java:2754-2766),
    /// which `ChangeStanceAction` calls (J:actions/watcher/ChangeStanceAction.java:57). No class
    /// overrides it.
    fn switched_stance(_g: &mut Game, _c: CardRef) {}

    /// `canUse(p, m)` (:945-953).
    fn can_use(g: &Game, c: CardRef, m: Option<MonRef>) -> bool {
        can_use_base(g, c, m)
    }

    /// `applyPowers()` (:2730-2816).
    fn apply_powers(g: &mut Game, c: CardRef) {
        apply_powers_base(g, c);
    }

    /// `calculateCardDamage(mo)` (:2845-2955).
    fn calculate_card_damage(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
        calculate_card_damage_base(g, c, mo);
    }

    /// `canPlay(card)` (:941-943).
    fn can_play(_g: &Game, _this: CardRef, _card: CardRef) -> bool {
        true
    }

    /// `triggerWhenDrawn()`.
    fn trigger_when_drawn(_g: &mut Game, _c: CardRef) {}

    /// `triggerOnEndOfPlayerTurn()` (:2682-2686): ethereal cards exhaust themselves.
    fn trigger_on_end_of_player_turn(g: &mut Game, c: CardRef) {
        trigger_on_end_of_player_turn_base(g, c);
    }

    /// `triggerOnEndOfTurnForPlayingCard()`.
    fn trigger_on_end_of_turn_for_playing_card(_g: &mut Game, _c: CardRef) {}

    /// `triggerOnOtherCardPlayed(c)`.
    fn trigger_on_other_card_played(_g: &mut Game, _this: CardRef, _c: CardRef) {}

    /// `triggerOnGainEnergy(e, dueToCard)`.
    fn trigger_on_gain_energy(_g: &mut Game, _c: CardRef, _e: i32, _due_to_card: bool) {}

    /// `triggerOnCardPlayed(cardPlayed)`.
    fn trigger_on_card_played(_g: &mut Game, _this: CardRef, _played: CardRef) {}

    /// `triggerOnManualDiscard()`.
    fn trigger_on_manual_discard(_g: &mut Game, _c: CardRef) {}

    /// `triggerOnExhaust()`.
    fn trigger_on_exhaust(_g: &mut Game, _c: CardRef) {}

    /// `triggerOnScry()` (:2703-2704), from `ScryAction` for the cards of the discard pile, on
    /// every call of its `update()` (J:actions/utility/ScryAction.java:64-66).
    fn trigger_on_scry(_g: &mut Game, _c: CardRef) {}

    // The scaffold copies a hook's signature into a stub that imports only its family's own
    // names, and its parameter rewrite mangles a `path::` (tools/scaffold/scaffold.py
    // `undoc_params`): the type's path is spelled out with spaces, which survive both and which
    // `cargo fmt` closes in the stub. Hence `rustfmt::skip` here.
    #[rustfmt::skip]
    /// `triggerExhaustedCardsOnStanceChange(newStance)` (:2706-2707), from `ChangeStanceAction`
    /// for the cards of the discard pile, after the stance changed
    /// (J:actions/watcher/ChangeStanceAction.java:59-61). A stance object is its id (`stances`).
    fn trigger_exhausted_cards_on_stance_change(_g: &mut Game, _c: CardRef, _new_stance: crate :: generated :: ids :: StanceId) {}

    /// `onChoseThisOption()` (:2721-2722), from the card reward screen in choose-one mode for
    /// the option card picked (J:screens/CardRewardScreen.java:100, :243).
    fn on_chose_this_option(_g: &mut Game, _c: CardRef) {}

    /// `onPlayCard(c, m)`.
    fn on_play_card(_g: &mut Game, _this: CardRef, _c: CardRef, _m: Option<MonRef>) {}

    /// `atTurnStart()`.
    fn at_turn_start(_g: &mut Game, _c: CardRef) {}

    /// `atTurnStartPreDraw()`.
    fn at_turn_start_pre_draw(_g: &mut Game, _c: CardRef) {}

    /// `tookDamage()`.
    fn took_damage(_g: &mut Game, _c: CardRef) {}

    /// `didDiscard()`.
    fn did_discard(_g: &mut Game, _c: CardRef) {}

    /// `onRetained()`.
    fn on_retained(_g: &mut Game, _c: CardRef) {}

    /// `onMoveToDiscard()` (called by `teleportToDiscardPile`).
    fn on_move_to_discard(_g: &mut Game, _c: CardRef) {}

    /// `onRemoveFromMasterDeck()` (:867-868), from `CardGroup.removeCard` on the master deck
    /// (J:cards/CardGroup.java:176-185): the card is a master-deck value, already removed.
    fn on_remove_from_master_deck(_g: &mut Game, _card: &Card) {}
}

/// `AbstractCard` itself: the base bodies, for a card whose class is not in the list. `use` and
/// `upgrade` are abstract in Java: using such a card stops the episode (`content_missing`), and
/// specs reject it before anything upgrades it.
pub struct Base;

impl Registered for Base {}

impl CardClass for Base {
    const PORTED: bool = false;

    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        if g.cards[c].card_type() == CardType::Status {
            crate::content_missing(g, "card use of an unported status card");
        } else {
            crate::content_missing(g, "card use of an unported card");
        }
    }

    fn upgrade(card: &mut Card) {
        if card.card_type() == CardType::Status {
            unreachable!(
                "upgrade of unported status card {:?} (specs reject unported cards)",
                card.id
            )
        } else {
            unreachable!(
                "upgrade of unported card {:?} (specs reject unported cards)",
                card.id
            )
        }
    }
}

/// The list of card classes, grouped by directory. From each line `CardId::X => module::Class`
/// it derives: a compile-time check that `module::ID` is `CardId::X`; [`Registered`] for the
/// class; the class's row in [`CLASSES`] (its entry in
/// `canonical_fields.json`; card classes have no private fields) and its arms in
/// [`is_implemented`] and, through `card_dispatch!`, in every dispatcher below.
macro_rules! card_classes {
    ($( $dir:ident { $( CardId::$id:ident => $m:ident :: $t:ident ),* $(,)? } )*) => {
        card_classes! { @emit ($) $( $( $id [$dir::$m::$t] ($dir::$m) )* )* }
    };
    (@emit ($d:tt) $( $id:ident [$t:ty] ($($seg:ident)::+) )*) => {
        $( const _: () = assert!(
            matches!($($seg)::+::ID, CardId::$id),
            concat!("the class list pairs ", stringify!($id), " with a module whose ID differs")
        ); )*
        $( impl Registered for $t {} )*

        /// Every class of the list, in list order.
        pub const CLASSES: &[ClassInfo<CardId>] = &[
            $( ClassInfo {
                id: CardId::$id,
                ported: <$t as CardClass>::PORTED,
                fields: &[],
            }, )*
        ];

        /// Whether `id` has a class in the list, ported or not: whether `canonical_fields`
        /// declares its class ([`CLASSES`]). The dump writes `f: null` for an id without one, as
        /// the oracle does for a class the export does not list (canonical_state.md §13): a card
        /// of another character before its class is registered.
        pub fn is_listed(id: CardId) -> bool {
            match id {
                $( CardId::$id => true, )*
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// Whether the engine implements a card class: its [`CardClass::PORTED`].
        pub fn is_implemented(id: CardId) -> bool {
            match id {
                $( CardId::$id => <$t as CardClass>::PORTED, )*
                // Every generated card id has a class since the colorless cards (M3 track X); the
                // fallback stays for the family's shape (a new id before its class).
                #[allow(unreachable_patterns)]
                _ => false,
            }
        }

        /// `card_dispatch!(id => method(args…))`: calls `method` of the class of `id` (the base
        /// bodies for an id outside the list).
        macro_rules! card_dispatch {
            ($d idv:expr => $d hook:ident ( $d ( $d a:expr ),* )) => {
                match $d idv {
                    $( CardId::$id => <$t as CardClass>::$d hook( $d ( $d a ),* ), )*
                    #[allow(unreachable_patterns)]
                    _ => <Base as CardClass>::$d hook( $d ( $d a ),* ),
                }
            };
        }
    };
}

card_classes! {
    colorless {
        CardId::Apotheosis => apotheosis::Apotheosis,
        CardId::BandageUp => bandage_up::BandageUp,
        CardId::Bite => bite::Bite,
        CardId::Blind => blind::Blind,
        CardId::Chrysalis => chrysalis::Chrysalis,
        CardId::DarkShackles => dark_shackles::DarkShackles,
        CardId::DeepBreath => deep_breath::DeepBreath,
        CardId::Discovery => discovery::Discovery,
        CardId::DramaticEntrance => dramatic_entrance::DramaticEntrance,
        CardId::Enlightenment => enlightenment::Enlightenment,
        CardId::Finesse => finesse::Finesse,
        CardId::FlashOfSteel => flash_of_steel::FlashOfSteel,
        CardId::Forethought => forethought::Forethought,
        CardId::Ghostly => apparition::Apparition,
        CardId::GoodInstincts => good_instincts::GoodInstincts,
        CardId::HandOfGreed => hand_of_greed::HandOfGreed,
        CardId::Impatience => impatience::Impatience,
        CardId::JAX => jax::JAX,
        CardId::JackOfAllTrades => jack_of_all_trades::JackOfAllTrades,
        CardId::Madness => madness::Madness,
        CardId::Magnetism => magnetism::Magnetism,
        CardId::MasterOfStrategy => master_of_strategy::MasterOfStrategy,
        CardId::Mayhem => mayhem::Mayhem,
        CardId::Metamorphosis => metamorphosis::Metamorphosis,
        CardId::MindBlast => mind_blast::MindBlast,
        CardId::Panacea => panacea::Panacea,
        CardId::Panache => panache::Panache,
        CardId::PanicButton => panic_button::PanicButton,
        CardId::Purity => purity::Purity,
        CardId::RitualDagger => ritual_dagger::RitualDagger,
        CardId::SadisticNature => sadistic_nature::SadisticNature,
        CardId::SecretTechnique => secret_technique::SecretTechnique,
        CardId::SecretWeapon => secret_weapon::SecretWeapon,
        CardId::SwiftStrike => swift_strike::SwiftStrike,
        CardId::TheBomb => the_bomb::TheBomb,
        CardId::ThinkingAhead => thinking_ahead::ThinkingAhead,
        CardId::Transmutation => transmutation::Transmutation,
        CardId::Trip => trip::Trip,
        CardId::Violence => violence::Violence,
    }
    red {
        CardId::Anger => anger::Anger,
        CardId::Armaments => armaments::Armaments,
        CardId::Barricade => barricade::Barricade,
        CardId::Bash => bash::Bash,
        CardId::BattleTrance => battle_trance::BattleTrance,
        CardId::Berserk => berserk::Berserk,
        CardId::BloodForBlood => blood_for_blood::BloodForBlood,
        CardId::Bloodletting => bloodletting::Bloodletting,
        CardId::Bludgeon => bludgeon::Bludgeon,
        CardId::BodySlam => body_slam::BodySlam,
        CardId::Brutality => brutality::Brutality,
        CardId::BurningPact => burning_pact::BurningPact,
        CardId::Carnage => carnage::Carnage,
        CardId::Clash => clash::Clash,
        CardId::Cleave => cleave::Cleave,
        CardId::Clothesline => clothesline::Clothesline,
        CardId::Combust => combust::Combust,
        CardId::Corruption => corruption::Corruption,
        CardId::DarkEmbrace => dark_embrace::DarkEmbrace,
        CardId::DefendR => defend_red::DefendRed,
        CardId::DemonForm => demon_form::DemonForm,
        CardId::Disarm => disarm::Disarm,
        CardId::DoubleTap => double_tap::DoubleTap,
        CardId::Dropkick => dropkick::Dropkick,
        CardId::DualWield => dual_wield::DualWield,
        CardId::Entrench => entrench::Entrench,
        CardId::Evolve => evolve::Evolve,
        CardId::Exhume => exhume::Exhume,
        CardId::Feed => feed::Feed,
        CardId::FeelNoPain => feel_no_pain::FeelNoPain,
        CardId::FiendFire => fiend_fire::FiendFire,
        CardId::FireBreathing => fire_breathing::FireBreathing,
        CardId::FlameBarrier => flame_barrier::FlameBarrier,
        CardId::Flex => flex::Flex,
        CardId::GhostlyArmor => ghostly_armor::GhostlyArmor,
        CardId::Havoc => havoc::Havoc,
        CardId::Headbutt => headbutt::Headbutt,
        CardId::HeavyBlade => heavy_blade::HeavyBlade,
        CardId::Hemokinesis => hemokinesis::Hemokinesis,
        CardId::Immolate => immolate::Immolate,
        CardId::Impervious => impervious::Impervious,
        CardId::InfernalBlade => infernal_blade::InfernalBlade,
        CardId::Inflame => inflame::Inflame,
        CardId::Intimidate => intimidate::Intimidate,
        CardId::IronWave => iron_wave::IronWave,
        CardId::Juggernaut => juggernaut::Juggernaut,
        CardId::LimitBreak => limit_break::LimitBreak,
        CardId::Metallicize => metallicize::Metallicize,
        CardId::Offering => offering::Offering,
        CardId::PerfectedStrike => perfected_strike::PerfectedStrike,
        CardId::PommelStrike => pommel_strike::PommelStrike,
        CardId::PowerThrough => power_through::PowerThrough,
        CardId::Pummel => pummel::Pummel,
        CardId::Rage => rage::Rage,
        CardId::Rampage => rampage::Rampage,
        CardId::Reaper => reaper::Reaper,
        CardId::RecklessCharge => reckless_charge::RecklessCharge,
        CardId::Rupture => rupture::Rupture,
        CardId::SearingBlow => searing_blow::SearingBlow,
        CardId::SecondWind => second_wind::SecondWind,
        CardId::SeeingRed => seeing_red::SeeingRed,
        CardId::Sentinel => sentinel::Sentinel,
        CardId::SeverSoul => sever_soul::SeverSoul,
        CardId::Shockwave => shockwave::Shockwave,
        CardId::ShrugItOff => shrug_it_off::ShrugItOff,
        CardId::SpotWeakness => spot_weakness::SpotWeakness,
        CardId::StrikeR => strike_red::StrikeRed,
        CardId::SwordBoomerang => sword_boomerang::SwordBoomerang,
        CardId::Thunderclap => thunder_clap::ThunderClap,
        CardId::TrueGrit => true_grit::TrueGrit,
        CardId::TwinStrike => twin_strike::TwinStrike,
        CardId::Uppercut => uppercut::Uppercut,
        CardId::Warcry => warcry::Warcry,
        CardId::Whirlwind => whirlwind::Whirlwind,
        CardId::WildStrike => wild_strike::WildStrike,
    }
    status {
        CardId::Burn => burn::Burn,
        CardId::Dazed => dazed::Dazed,
        CardId::Slimed => slimed::Slimed,
        CardId::Void => void_card::VoidCard,
        CardId::Wound => wound::Wound,
    }
    curses {
        CardId::AscendersBane => ascenders_bane::AscendersBane,
        CardId::Clumsy => clumsy::Clumsy,
        CardId::CurseOfTheBell => curse_of_the_bell::CurseOfTheBell,
        CardId::Decay => decay::Decay,
        CardId::Doubt => doubt::Doubt,
        CardId::Injury => injury::Injury,
        CardId::Necronomicurse => necronomicurse::Necronomicurse,
        CardId::Normality => normality::Normality,
        CardId::Pain => pain::Pain,
        CardId::Parasite => parasite::Parasite,
        CardId::Pride => pride::Pride,
        CardId::Regret => regret::Regret,
        CardId::Shame => shame::Shame,
        CardId::Writhe => writhe::Writhe,
    }
    green {
        CardId::AThousandCuts => a_thousand_cuts::AThousandCuts,
        CardId::Accuracy => accuracy::Accuracy,
        CardId::Acrobatics => acrobatics::Acrobatics,
        CardId::Adrenaline => adrenaline::Adrenaline,
        CardId::AfterImage => after_image::AfterImage,
        CardId::AllOutAttack => all_out_attack::AllOutAttack,
        CardId::Backflip => backflip::Backflip,
        CardId::Backstab => backstab::Backstab,
        CardId::Bane => bane::Bane,
        CardId::BladeDance => blade_dance::BladeDance,
        CardId::Blur => blur::Blur,
        CardId::BouncingFlask => bouncing_flask::BouncingFlask,
        CardId::BulletTime => bullet_time::BulletTime,
        CardId::Burst => burst::Burst,
        CardId::CalculatedGamble => calculated_gamble::CalculatedGamble,
        CardId::Caltrops => caltrops::Caltrops,
        CardId::Catalyst => catalyst::Catalyst,
        CardId::Choke => choke::Choke,
        CardId::CloakAndDagger => cloak_and_dagger::CloakAndDagger,
        CardId::Concentrate => concentrate::Concentrate,
        CardId::CorpseExplosion => corpse_explosion::CorpseExplosion,
        CardId::CripplingPoison => crippling_poison::CripplingPoison,
        CardId::DaggerSpray => dagger_spray::DaggerSpray,
        CardId::DaggerThrow => dagger_throw::DaggerThrow,
        CardId::Dash => dash::Dash,
        CardId::DeadlyPoison => deadly_poison::DeadlyPoison,
        CardId::DefendG => defend_green::DefendGreen,
        CardId::Deflect => deflect::Deflect,
        CardId::DieDieDie => die_die_die::DieDieDie,
        CardId::Distraction => distraction::Distraction,
        CardId::DodgeAndRoll => dodge_and_roll::DodgeAndRoll,
        CardId::Doppelganger => doppelganger::Doppelganger,
        CardId::EndlessAgony => endless_agony::EndlessAgony,
        CardId::Envenom => envenom::Envenom,
        CardId::EscapePlan => escape_plan::EscapePlan,
        CardId::Eviscerate => eviscerate::Eviscerate,
        CardId::Expertise => expertise::Expertise,
        CardId::Finisher => finisher::Finisher,
        CardId::Flechettes => flechettes::Flechettes,
        CardId::FlyingKnee => flying_knee::FlyingKnee,
        CardId::Footwork => footwork::Footwork,
        CardId::GlassKnife => glass_knife::GlassKnife,
        CardId::GrandFinale => grand_finale::GrandFinale,
        CardId::HeelHook => heel_hook::HeelHook,
        CardId::InfiniteBlades => infinite_blades::InfiniteBlades,
        CardId::LegSweep => leg_sweep::LegSweep,
        CardId::Malaise => malaise::Malaise,
        CardId::MasterfulStab => masterful_stab::MasterfulStab,
        CardId::Neutralize => neutralize::Neutralize,
        CardId::NightTerror => nightmare::Nightmare,
        CardId::NoxiousFumes => noxious_fumes::NoxiousFumes,
        CardId::Outmaneuver => outmaneuver::Outmaneuver,
        CardId::PhantasmalKiller => phantasmal_killer::PhantasmalKiller,
        CardId::PiercingWail => piercing_wail::PiercingWail,
        CardId::PoisonedStab => poisoned_stab::PoisonedStab,
        CardId::Predator => predator::Predator,
        CardId::Prepared => prepared::Prepared,
        CardId::QuickSlash => quick_slash::QuickSlash,
        CardId::Reflex => reflex::Reflex,
        CardId::RiddleWithHoles => riddle_with_holes::RiddleWithHoles,
        CardId::Setup => setup::Setup,
        CardId::Skewer => skewer::Skewer,
        CardId::Slice => slice_card::Slice,
        CardId::StormOfSteel => storm_of_steel::StormOfSteel,
        CardId::StrikeG => strike_green::StrikeGreen,
        CardId::SuckerPunch => sucker_punch::SuckerPunch,
        CardId::Survivor => survivor::Survivor,
        CardId::Tactician => tactician::Tactician,
        CardId::Terror => terror::Terror,
        CardId::ToolsOfTheTrade => tools_of_the_trade::ToolsOfTheTrade,
        CardId::UnderhandedStrike => sneaky_strike::SneakyStrike,
        CardId::Unload => unload::Unload,
        CardId::Venomology => alchemize::Alchemize,
        CardId::WellLaidPlans => well_laid_plans::WellLaidPlans,
        CardId::WraithFormV2 => wraith_form::WraithForm,
    }
    temp_cards {
        CardId::Beta => beta::Beta,
        CardId::Expunger => expunger::Expunger,
        CardId::Insight => insight::Insight,
        CardId::Miracle => miracle::Miracle,
        CardId::Omega => omega::Omega,
        CardId::Safety => safety::Safety,
        CardId::Shiv => shiv::Shiv,
        CardId::Smite => smite::Smite,
        CardId::ThroughViolence => through_violence::ThroughViolence,
    }
    blue {
        CardId::Aggregate => aggregate::Aggregate,
        CardId::AllForOne => all_for_one::AllForOne,
        CardId::Amplify => amplify::Amplify,
        CardId::AutoShields => auto_shields::AutoShields,
        CardId::BallLightning => ball_lightning::BallLightning,
        CardId::Barrage => barrage::Barrage,
        CardId::BeamCell => beam_cell::BeamCell,
        CardId::BiasedCognition => biased_cognition::BiasedCognition,
        CardId::Blizzard => blizzard::Blizzard,
        CardId::BootSequence => boot_sequence::BootSequence,
        CardId::Buffer => buffer::Buffer,
        CardId::Capacitor => capacitor::Capacitor,
        CardId::Chaos => chaos::Chaos,
        CardId::Chill => chill::Chill,
        CardId::ColdSnap => cold_snap::ColdSnap,
        CardId::CompileDriver => compile_driver::CompileDriver,
        CardId::ConserveBattery => conserve_battery::ConserveBattery,
        CardId::Consume => consume::Consume,
        CardId::Coolheaded => coolheaded::Coolheaded,
        CardId::CoreSurge => core_surge::CoreSurge,
        CardId::CreativeAI => creative_ai::CreativeAI,
        CardId::Darkness => darkness::Darkness,
        CardId::DefendB => defend_blue::DefendBlue,
        CardId::Defragment => defragment::Defragment,
        CardId::DoomAndGloom => doom_and_gloom::DoomAndGloom,
        CardId::DoubleEnergy => double_energy::DoubleEnergy,
        CardId::Dualcast => dualcast::Dualcast,
        CardId::EchoForm => echo_form::EchoForm,
        CardId::Electrodynamics => electrodynamics::Electrodynamics,
        CardId::FTL => ftl::FTL,
        CardId::Fission => fission::Fission,
        CardId::ForceField => force_field::ForceField,
        CardId::Fusion => fusion::Fusion,
        CardId::Gash => claw::Claw,
        CardId::GeneticAlgorithm => genetic_algorithm::GeneticAlgorithm,
        CardId::Glacier => glacier::Glacier,
        CardId::GoForTheEyes => go_for_the_eyes::GoForTheEyes,
        CardId::Heatsinks => heatsinks::Heatsinks,
        CardId::HelloWorld => hello_world::HelloWorld,
        CardId::Hologram => hologram::Hologram,
        CardId::Hyperbeam => hyperbeam::Hyperbeam,
        CardId::Leap => leap::Leap,
        CardId::Lockon => lock_on::LockOn,
        CardId::Loop => loop_::Loop,
        CardId::MachineLearning => machine_learning::MachineLearning,
        CardId::Melter => melter::Melter,
        CardId::MeteorStrike => meteor_strike::MeteorStrike,
        CardId::MultiCast => multi_cast::MultiCast,
        CardId::Rainbow => rainbow::Rainbow,
        CardId::Reboot => reboot::Reboot,
        CardId::Rebound => rebound::Rebound,
        CardId::Recycle => recycle_card::Recycle,
        CardId::Redo => recursion::Recursion,
        CardId::ReinforcedBody => reinforced_body::ReinforcedBody,
        CardId::Reprogram => reprogram::Reprogram,
        CardId::RipAndTear => rip_and_tear::RipAndTear,
        CardId::Scrape => scrape::Scrape,
        CardId::Seek => seek::Seek,
        CardId::SelfRepair => self_repair::SelfRepair,
        CardId::Skim => skim::Skim,
        CardId::Stack => stack_card::Stack,
        CardId::StaticDischarge => static_discharge::StaticDischarge,
        CardId::Steam => steam_barrier::SteamBarrier,
        CardId::SteamPower => overclock::Overclock,
        CardId::Storm => storm::Storm,
        CardId::Streamline => streamline::Streamline,
        CardId::StrikeB => strike_blue::StrikeBlue,
        CardId::Sunder => sunder::Sunder,
        CardId::SweepingBeam => sweeping_beam::SweepingBeam,
        CardId::Tempest => tempest::Tempest,
        CardId::ThunderStrike => thunder_strike::ThunderStrike,
        CardId::Turbo => turbo::Turbo,
        CardId::Undo => equilibrium::Equilibrium,
        CardId::WhiteNoise => white_noise::WhiteNoise,
        CardId::Zap => zap::Zap,
    }
    purple {
        CardId::Adaptation => rushdown::Rushdown,
        CardId::Alpha => alpha::Alpha,
        CardId::BattleHymn => battle_hymn::BattleHymn,
        CardId::Blasphemy => blasphemy::Blasphemy,
        CardId::BowlingBash => bowling_bash::BowlingBash,
        CardId::Brilliance => brilliance::Brilliance,
        CardId::CarveReality => carve_reality::CarveReality,
        CardId::ClearTheMind => tranquility::Tranquility,
        CardId::Collect => collect_card::Collect,
        CardId::Conclude => conclude::Conclude,
        CardId::ConjureBlade => conjure_blade::ConjureBlade,
        CardId::Consecrate => consecrate::Consecrate,
        CardId::Crescendo => crescendo::Crescendo,
        CardId::CrushJoints => crush_joints::CrushJoints,
        CardId::CutThroughFate => cut_through_fate::CutThroughFate,
        CardId::DeceiveReality => deceive_reality::DeceiveReality,
        CardId::DefendP => defend_watcher::DefendWatcher,
        CardId::DeusExMachina => deus_ex_machina::DeusExMachina,
        CardId::DevaForm => deva_form::DevaForm,
        CardId::Devotion => devotion::Devotion,
        CardId::EmptyBody => empty_body::EmptyBody,
        CardId::EmptyFist => empty_fist::EmptyFist,
        CardId::EmptyMind => empty_mind::EmptyMind,
        CardId::Eruption => eruption::Eruption,
        CardId::Establishment => establishment::Establishment,
        CardId::Evaluate => evaluate::Evaluate,
        CardId::Fasting2 => fasting::Fasting,
        CardId::FearNoEvil => fear_no_evil::FearNoEvil,
        CardId::FlurryOfBlows => flurry_of_blows::FlurryOfBlows,
        CardId::FlyingSleeves => flying_sleeves::FlyingSleeves,
        CardId::FollowUp => follow_up_card::FollowUp,
        CardId::ForeignInfluence => foreign_influence::ForeignInfluence,
        CardId::Halt => halt::Halt,
        CardId::Indignation => indignation::Indignation,
        CardId::InnerPeace => inner_peace::InnerPeace,
        CardId::Judgement => judgement::Judgement,
        CardId::JustLucky => just_lucky::JustLucky,
        CardId::LessonLearned => lesson_learned::LessonLearned,
        CardId::LikeWater => like_water::LikeWater,
        CardId::MasterReality => master_reality::MasterReality,
        CardId::Meditate => meditate::Meditate,
        CardId::MentalFortress => mental_fortress::MentalFortress,
        CardId::Nirvana => nirvana::Nirvana,
        CardId::Omniscience => omniscience::Omniscience,
        CardId::PathToVictory => pressure_points::PressurePoints,
        CardId::Perseverance => perseverance::Perseverance,
        CardId::Pray => pray::Pray,
        CardId::Prostrate => prostrate::Prostrate,
        CardId::Protect => protect::Protect,
        CardId::Ragnarok => ragnarok::Ragnarok,
        CardId::ReachHeaven => reach_heaven::ReachHeaven,
        CardId::Sanctity => sanctity::Sanctity,
        CardId::SandsOfTime => sands_of_time::SandsOfTime,
        CardId::SashWhip => sash_whip::SashWhip,
        CardId::Scrawl => scrawl::Scrawl,
        CardId::SignatureMove => signature_move::SignatureMove,
        CardId::SpiritShield => spirit_shield::SpiritShield,
        CardId::StrikeP => strike_purple::StrikePurple,
        CardId::Study => study::Study,
        CardId::Swivel => swivel::Swivel,
        CardId::TalkToTheHand => talk_to_the_hand::TalkToTheHand,
        CardId::Tantrum => tantrum::Tantrum,
        CardId::ThirdEye => third_eye::ThirdEye,
        CardId::Vault => vault::Vault,
        CardId::Vengeance => simmering_fury::SimmeringFury,
        CardId::Vigilance => vigilance::Vigilance,
        CardId::Wallop => wallop::Wallop,
        CardId::WaveOfTheHand => wave_of_the_hand::WaveOfTheHand,
        CardId::Weave => weave::Weave,
        CardId::WheelKick => wheel_kick::WheelKick,
        CardId::WindmillStrike => windmill_strike::WindmillStrike,
        CardId::Wireheading => foresight::Foresight,
        CardId::Wish => wish::Wish,
        CardId::Worship => worship::Worship,
        CardId::WreathOfFlame => wreath_of_flame::WreathOfFlame,
    }
    option_cards {
        CardId::BecomeAlmighty => become_almighty::BecomeAlmighty,
        CardId::Calm => choose_calm::ChooseCalm,
        CardId::FameAndFortune => fame_and_fortune::FameAndFortune,
        CardId::LiveForever => live_forever::LiveForever,
        CardId::Wrath => choose_wrath::ChooseWrath,
    }
}

// ---------------------------------------------------------------------------------------------
// Dispatchers: each calls the method of the card's class.

/// `use(p, m)`.
pub fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
    card_dispatch!(g.cards[c].id => use_(g, c, m))
}

/// `upgrade()`: the class's body, ungated. The engine's own paths call [`upgrade_in`], which
/// stops the episode on a card whose class is not ported (a stub's `upgrade` is `todo!`); this
/// stays for the class files' own bodies, the copy of an upgraded card
/// ([`make_stat_equivalent_copy_base`]), a validated spec (`card_library::get_copy`), the env's
/// edits and the tests.
pub fn upgrade(card: &mut Card) {
    card_dispatch!(card.id => upgrade(card))
}

/// Where the card [`upgrade_in`] upgrades lives.
pub enum CardAt<'a> {
    /// `g.player.master_deck[i]`.
    Master(usize),
    /// `g.cards[c]`, a card object of the arena.
    Arena(CardRef),
    /// A card value outside the game (a new card before it is pushed).
    Value(&'a mut Card),
}

/// `upgrade()` behind the held card's content gate ([`content_gate`]), the one path of every
/// upgrade in the engine (relics' `onEquip` such as Whetstone, War Paint and Tiny House, the
/// transforms' auto-upgrade such as Astrolabe's, events, the rest site, Neow, actions): a card
/// whose class is not `PORTED` stops the episode `Unimplemented` with its id and is left as it
/// was; `false` then. Not Java (the gate); for a ported class it is `upgrade()`.
pub fn upgrade_in(g: &mut Game, at: CardAt<'_>) -> bool {
    let id = match &at {
        CardAt::Master(i) => g.player.master_deck[*i].id,
        CardAt::Arena(c) => g.cards[*c].id,
        CardAt::Value(card) => card.id,
    };
    if !content_gate(g, id) {
        return false;
    }
    match at {
        CardAt::Master(i) => upgrade(&mut g.player.master_deck[i]),
        CardAt::Arena(c) => upgrade(&mut g.cards[c]),
        CardAt::Value(card) => upgrade(card),
    }
    true
}

/// `canUpgrade()`.
pub fn can_upgrade(card: &Card) -> bool {
    card_dispatch!(card.id => can_upgrade(card))
}

/// `src.makeCopy()` of a card no game holds (the library's instance, a test's card), with `p`
/// as `AbstractDungeon.player`: the class's copy without the construction hooks. A copy of a
/// card of the game is [`make_copy_in`] (docs/PORTING.md, "Copying a card").
pub fn make_copy_of_detached(p: &Player, src: &Card, ids: &mut IdGen) -> Card {
    card_dispatch!(src.id => make_copy(p, src, ids))
}

/// `src.makeStatEquivalentCopy()` of a card no game holds, with `p` as `AbstractDungeon.player`:
/// without the construction hooks. A copy of a card of the game is
/// [`make_stat_equivalent_copy_in`] (docs/PORTING.md, "Copying a card").
pub fn make_stat_equivalent_copy_detached(p: &Player, src: &Card, ids: &mut IdGen) -> Card {
    card_dispatch!(src.id => make_stat_equivalent_copy(p, src, ids))
}

/// [`CardClass::on_construct`].
///
/// Skipped for a class that is not `PORTED` (by construction, not Java): rewards, Neow, the shop
/// and transforms build cards of unported classes without stopping, and a stub's hook is
/// `todo!`. The skipped values are never read by a played card: an unported card stops the run
/// at the next fight's deck gate, and in combat the pools' choke point stops an unported pick
/// before it is built (ForceField); no generic site builds a Shiv (SPECIAL), and its makers are
/// its own class's ported leaves (rule 7).
pub fn on_construct(g: &Game, card: &mut Card) {
    if !is_implemented(card.id) {
        return;
    }
    card_dispatch!(card.id => on_construct(g, card))
}

/// [`CardClass::on_make_copy`].
///
/// Skipped for a class that is not `PORTED`, as [`on_construct`]: Eviscerate's write happens in
/// COMBAT only, where an unported card is never held: `preBattlePrep`'s deck gate stops the fight
/// before `initializeDeck` copies the master deck, and the pools' choke point stops an unported
/// pick in combat; out of combat (an event's copy) the stub would be reached, and the skip keeps
/// it from it.
pub fn on_make_copy(g: &Game, src: &mut Card) {
    if !is_implemented(src.id) {
        return;
    }
    card_dispatch!(src.id => on_make_copy(g, src))
}

/// `switchedStance()`.
pub fn switched_stance(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => switched_stance(g, c))
}

/// `canUse(p, m)`.
pub fn can_use(g: &Game, c: CardRef, m: Option<MonRef>) -> bool {
    card_dispatch!(g.cards[c].id => can_use(g, c, m))
}

/// `applyPowers()`.
pub fn apply_powers(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => apply_powers(g, c))
}

/// `applyPowers()` on the master deck's card at `i` (RitualDaggerAction's kill,
/// J:actions/unique/RitualDaggerAction.java:32-39): the engine holds the master deck as values
/// outside the combat arena, so (not Java) the value is copied into a fresh arena object, the
/// class's `applyPowers` runs on that object with the game as it is, and the result is copied
/// back. No pile, holder or effect ever reaches the copy, so the canonical dump never sees it.
pub fn apply_powers_master_deck(g: &mut Game, i: usize) {
    let tmp = g.cards.push(g.player.master_deck[i].clone());
    apply_powers(g, tmp);
    g.player.master_deck[i] = g.cards[tmp].clone();
}

/// `calculateCardDamage(mo)`.
pub fn calculate_card_damage(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
    card_dispatch!(g.cards[c].id => calculate_card_damage(g, c, mo))
}

/// `canPlay(card)`.
pub fn can_play(g: &Game, this: CardRef, card: CardRef) -> bool {
    card_dispatch!(g.cards[this].id => can_play(g, this, card))
}

/// `triggerWhenDrawn()`.
pub fn trigger_when_drawn(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => trigger_when_drawn(g, c))
}

/// `triggerOnEndOfPlayerTurn()`.
pub fn trigger_on_end_of_player_turn(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => trigger_on_end_of_player_turn(g, c))
}

/// `triggerOnEndOfTurnForPlayingCard()`.
pub fn trigger_on_end_of_turn_for_playing_card(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => trigger_on_end_of_turn_for_playing_card(g, c))
}

/// `triggerOnOtherCardPlayed(c)`.
pub fn trigger_on_other_card_played(g: &mut Game, this: CardRef, c: CardRef) {
    card_dispatch!(g.cards[this].id => trigger_on_other_card_played(g, this, c))
}

/// `triggerOnGainEnergy(e, dueToCard)`.
pub fn trigger_on_gain_energy(g: &mut Game, c: CardRef, e: i32, due_to_card: bool) {
    card_dispatch!(g.cards[c].id => trigger_on_gain_energy(g, c, e, due_to_card))
}

/// `triggerOnCardPlayed(cardPlayed)`.
pub fn trigger_on_card_played(g: &mut Game, this: CardRef, played: CardRef) {
    card_dispatch!(g.cards[this].id => trigger_on_card_played(g, this, played))
}

/// `triggerOnManualDiscard()`.
pub fn trigger_on_manual_discard(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => trigger_on_manual_discard(g, c))
}

/// `triggerOnExhaust()`.
pub fn trigger_on_exhaust(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => trigger_on_exhaust(g, c))
}

/// `triggerOnScry()`.
pub fn trigger_on_scry(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => trigger_on_scry(g, c))
}

/// `triggerExhaustedCardsOnStanceChange(newStance)`.
pub fn trigger_exhausted_cards_on_stance_change(g: &mut Game, c: CardRef, new_stance: StanceId) {
    card_dispatch!(g.cards[c].id => trigger_exhausted_cards_on_stance_change(g, c, new_stance))
}

/// `onChoseThisOption()`.
pub fn on_chose_this_option(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => on_chose_this_option(g, c))
}

/// `onPlayCard(c, m)`.
pub fn on_play_card(g: &mut Game, this: CardRef, c: CardRef, m: Option<MonRef>) {
    card_dispatch!(g.cards[this].id => on_play_card(g, this, c, m))
}

/// `atTurnStart()`.
pub fn at_turn_start(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => at_turn_start(g, c))
}

/// `atTurnStartPreDraw()`.
pub fn at_turn_start_pre_draw(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => at_turn_start_pre_draw(g, c))
}

/// `tookDamage()`.
pub fn took_damage(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => took_damage(g, c))
}

/// `didDiscard()`.
pub fn did_discard(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => did_discard(g, c))
}

/// `onRetained()`.
pub fn on_retained(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => on_retained(g, c))
}

/// `onMoveToDiscard()` (called by `teleportToDiscardPile`).
pub fn on_move_to_discard(g: &mut Game, c: CardRef) {
    card_dispatch!(g.cards[c].id => on_move_to_discard(g, c))
}

/// `onRemoveFromMasterDeck()` on a master-deck card value.
pub fn on_remove_from_master_deck(g: &mut Game, card: &Card) {
    card_dispatch!(card.id => on_remove_from_master_deck(g, card))
}

/// Not Java: the content gate for a card the player already holds (DESIGN §7.8's rule, as
/// `relics::content_gate` for a relic): whether the class of `id` is ported; if not, the episode
/// stops `Unimplemented` with the card's id, and the caller runs nothing of the class. The gate
/// stands where a held card's class first runs out of the class's own fight (a run of another
/// character holds its starter deck before its cards are ported: Neow's upgrade, the first
/// fight); a stub's bodies are `todo!`.
pub fn content_gate(g: &mut Game, id: CardId) -> bool {
    if is_implemented(id) {
        true
    } else {
        crate::content_missing(g, id.java_id());
        false
    }
}

/// The jar's `CardColor` of a card id (static).
pub fn color(id: CardId) -> CardColor {
    id.def().color
}
