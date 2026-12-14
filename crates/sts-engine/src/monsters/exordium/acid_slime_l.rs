//! Java: com/megacrit/cardcrawl/monsters/exordium/AcidSlime_L.java. The A2/A7/A17 branches are
//! ported literally and verified by lockstep (the spec's `ascension`).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::common::spawn_monster_action::SpawnMonsterAction;
use crate::actions::common::suicide_action::SuicideAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::can_lose_action::CanLoseAction;
use crate::actions::unique::cannot_lose_action::CannotLoseAction;
use crate::actions::utility::hide_health_bar_action::HideHealthBarAction;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::{CardId, MonsterId};
use crate::monsters::exordium::acid_slime_m;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster, monster_group};
use crate::powers::{split_power, weak_power};
use crate::rng;
use crate::rooms::RoomClass;
use crate::site;

/// `AcidSlimeL`.
pub struct AcidSlimeL;

/// The generated id the class registers under (`MonsterId::AcidSlimeL`).
pub const ID: MonsterId = MonsterId::AcidSlimeL;

crate::java_fields! {
    /// J:monsters/exordium/AcidSlime_L.java:56-58. `saveX` places the split's children (their
    /// `drawX` decides where `SpawnMonsterAction` inserts them); `saveY` only feeds their `y`.
    pub struct Fields {
        save_x: f32 = "saveX",
        save_y: f32 = "saveY",
        split_triggered: bool = "splitTriggered",
    }
}

/// `SLIME_TACKLE` (:52).
pub const SLIME_TACKLE: i8 = 1;
/// `NORMAL_TACKLE` (:53).
pub const NORMAL_TACKLE: i8 = 2;
/// `SPLIT` (:54).
pub const SPLIT: i8 = 3;
/// `WEAK_LICK` (:55).
pub const WEAK_LICK: i8 = 4;

/// `new AcidSlime_L(x, y)` (:60-67): `this(x, y, 0, 69)`, then `setHp` (one `monsterHpRng`
/// draw). The monster joins the current group.
pub fn new(g: &mut Game, x: f32, y: f32) -> MonRef {
    let r = new_2(g, x, y, 0, 69);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 68, 72);
    } else {
        abstract_monster::set_hp(g, r, 65, 69);
    }
    r
}

/// `new AcidSlime_L(x, y, poisonAmount, newHealth)` (:69-91): the form Slime Boss's split calls
/// directly. `SplitPower` goes straight into `powers` (no `ApplyPowerAction`). The monster joins
/// the current group.
pub fn new_2(g: &mut Game, x: f32, y: f32, poison_amount: i32, new_health: i32) -> MonRef {
    let r = g.mons.alloc_ref();
    // super(..., ignoreBlights = true): the Endless blight is out of scope either way.
    let ai = MonsterAi::AcidSlimeL(Fields {
        save_x: x,
        save_y: y,
        split_triggered: false,
    });
    g.mons.push_new(r, ID, new_health, x, ai);
    let (w_tackle, n_tackle) = if g.ascension_level >= 2 {
        (12, 18)
    } else {
        (11, 16)
    };
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(Some(me), w_tackle));
    mo.damage.push(DamageInfo::normal(Some(me), n_tackle));
    let p = g.powers.alloc(split_power::new(me));
    g.mons.get_mut(r).c.powers.push(p);
    if poison_amount >= 1 {
        // this.powers.add(new PoisonPower(this, this, poisonAmount)): no caller passes poison.
        crate::content_missing(g, "AcidSlime_L with poison (PoisonPower)");
    }
    // loadAnimation, MathUtils.random() animation time, SlimeAnimListener: cosmetic
    r
}

impl MonsterClass for AcidSlimeL {
    /// Everything it creates (SplitPower, Weak through ApplyPowerAction, Slimed through
    /// MakeTempCardInDiscardAction, the split's actions and its two AcidSlime_M) is ported (T5).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("SLIME_TACKLE", SLIME_TACKLE),
        ("NORMAL_TACKLE", NORMAL_TACKLE),
        ("SPLIT", SPLIT),
        ("WEAK_LICK", WEAK_LICK),
    ];

    /// The A0 `getMove` leaves (:179-207), named like AcidSlime_M's: three `num` bands, each with
    /// one branch that draws (`randomBoolean()` at :181, `randomBoolean(0.4F)` at :191 and :200)
    /// and one that does not.
    const AI_LEAVES: &'static [&'static str] = &[
        "lt30_WOUND",
        "lt30_after2WOUND_bool_NORMAL",
        "lt30_after2WOUND_notbool_LICK",
        "lt70_NORMAL",
        "lt70_afterNORMAL_p40_WOUND",
        "lt70_afterNORMAL_notp40_LICK",
        "ge70_LICK",
        "ge70_after2LICK_p40_WOUND",
        "ge70_after2LICK_notp40_NORMAL",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` reads the history and draws
    /// booleans; `takeTurn` changes no field it reads and queues the roll after every move but
    /// SPLIT, after which the slime is gone ([`AcidSlimeL::script_after`]). The split's trigger
    /// (`damage`, at half HP: SPLIT with its intent at once, then a `SetMoveAction`) is public.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): SPLIT has no successor (:110-126: the slime dies); every
    /// other move is followed by the roll.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        if a.next_move != SPLIT {
            crate::move_dist::then_roll(g, m);
        }
    }

    /// `takeTurn()` (:94-133). SLIME_TACKLE: the attack, `SFXAction`, `damage[0]`, two Slimed in
    /// the discard pile, `RollMoveAction`. NORMAL_TACKLE: `damage[1]`, `RollMoveAction`.
    /// WEAK_LICK: Weak 2 on the player, `RollMoveAction`. SPLIT: [`split`]; no `RollMoveAction`.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            SLIME_TACKLE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                // new Slimed(): the template, held only by the action.
                let tmpl = abstract_card::make_copy(CardId::Slimed, &mut g.ids);
                let c = g.cards.push(tmpl);
                let a = MakeTempCardInDiscardAction::new(c, 2);
                add_to_bottom(g, Action::MakeTempCardInDiscard(a));
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            NORMAL_TACKLE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            SPLIT => {
                let (x, y) = (Self::f(g, m).save_x, Self::f(g, m).save_y);
                let xs = [x - 134.0, x + 134.0];
                split(g, m, |g, k, hp| acid_slime_m::new_with(g, xs[k], y, 0, hp));
                abstract_monster::set_move_named(g, m, SPLIT, Intent::Unknown);
            }
            WEAK_LICK => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                let p = weak_power::new(Creature::Player, 2, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            _ => {}
        }
    }

    /// `damage(info)` (:136-145): `super.damage(info)`, then the split trigger (see
    /// [`split_trigger`]).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
        if split_trigger(g, m, SPLIT, Self::f(g, m).split_triggered) {
            Self::f_mut(g, m).split_triggered = true;
        }
    }

    /// `getMove(num)` (:148-208). The draws are `randomBoolean()`, `randomBoolean(0.4F)` and, at
    /// A17, `randomBoolean(0.6F)` (float literals, `ldc float`; checked with javap).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let wound = g.mons.get(m).damage[0].base;
        let normal = g.mons.get(m).damage[1].base;
        let set_wound = |g: &mut Game| {
            abstract_monster::set_move_dmg(g, m, SLIME_TACKLE, Intent::AttackDebuff, wound);
        };
        let set_normal = |g: &mut Game| {
            abstract_monster::set_move_dmg(g, m, NORMAL_TACKLE, Intent::Attack, normal);
        };
        let set_lick = |g: &mut Game| {
            abstract_monster::set_move_named(g, m, WEAK_LICK, Intent::Debuff);
        };
        if g.ascension_level >= 17 {
            if num < 40 {
                if abstract_monster::last_two_moves(g, m, SLIME_TACKLE) {
                    if rng!(
                        g,
                        AiRng.random_boolean_chance(0.6),
                        site!("AcidSlime_L#getMove")
                    ) {
                        set_normal(g);
                    } else {
                        set_lick(g);
                    }
                } else {
                    set_wound(g);
                }
            } else if num < 70 {
                if abstract_monster::last_two_moves(g, m, NORMAL_TACKLE) {
                    if rng!(
                        g,
                        AiRng.random_boolean_chance(0.6),
                        site!("AcidSlime_L#getMove")
                    ) {
                        set_wound(g);
                    } else {
                        set_lick(g);
                    }
                } else {
                    set_normal(g);
                }
            } else if abstract_monster::last_move(g, m, WEAK_LICK) {
                if rng!(
                    g,
                    AiRng.random_boolean_chance(0.4),
                    site!("AcidSlime_L#getMove")
                ) {
                    set_wound(g);
                } else {
                    set_normal(g);
                }
            } else {
                set_lick(g);
            }
        } else if num < 30 {
            if abstract_monster::last_two_moves(g, m, SLIME_TACKLE) {
                if rng!(g, AiRng.random_boolean(), site!("AcidSlime_L#getMove")) {
                    cov_leaf!(g, ID, 1);
                    set_normal(g);
                } else {
                    cov_leaf!(g, ID, 2);
                    set_lick(g);
                }
            } else {
                cov_leaf!(g, ID, 0);
                set_wound(g);
            }
        } else if num < 70 {
            if abstract_monster::last_move(g, m, NORMAL_TACKLE) {
                if rng!(
                    g,
                    AiRng.random_boolean_chance(0.4),
                    site!("AcidSlime_L#getMove")
                ) {
                    cov_leaf!(g, ID, 4);
                    set_wound(g);
                } else {
                    cov_leaf!(g, ID, 5);
                    set_lick(g);
                }
            } else {
                cov_leaf!(g, ID, 3);
                set_normal(g);
            }
        } else if abstract_monster::last_two_moves(g, m, WEAK_LICK) {
            if rng!(
                g,
                AiRng.random_boolean_chance(0.4),
                site!("AcidSlime_L#getMove")
            ) {
                cov_leaf!(g, ID, 7);
                set_wound(g);
            } else {
                cov_leaf!(g, ID, 8);
                set_normal(g);
            }
        } else {
            cov_leaf!(g, ID, 6);
            set_lick(g);
        }
    }

    /// `die()` (:211-225): see [`die_after_super`].
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        die_after_super(g, m);
    }

    /// Not Java: SPLIT's two AcidSlime_M (:117-125).
    fn spawns() -> &'static [MonsterId] {
        &[MonsterId::AcidSlimeM, MonsterId::AcidSlimeM]
    }
}

/// The large slimes' split move (J:monsters/exordium/AcidSlime_L.java:110-126,
/// SpikeSlime_L.java:96-113, the same code; SlimeBoss.java's differs only in its children):
/// `CannotLoseAction`, the shake animation, `HideHealthBarAction`, `SuicideAction(this, false)` (a
/// death without relics or `onDeath`), a Wait, `SFXAction`, then one `SpawnMonsterAction(child,
/// false)` for each of two children, and `CanLoseAction`. `child(g, k, hp)` builds child `k` (0,
/// then 1) with `hp`, the splitting monster's `currentHealth` when the move is taken: a large
/// slime's are its medium class at `saveX - 134.0F` and `saveX + 134.0F` (the
/// `saveY + MathUtils.random(-4.0F, 4.0F)` of their `y` is unseeded and cosmetic). Java builds
/// each child as the action's argument, so it is detached from the list until the action adds it.
pub fn split(g: &mut Game, m: MonRef, child: impl Fn(&mut Game, usize, i32) -> MonRef) {
    let me = Creature::Monster(m);
    add_to_bottom(g, Action::CannotLose(CannotLoseAction::new()));
    add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateShake));
    add_to_bottom(g, Action::HideHealthBar(HideHealthBarAction::new(me)));
    add_to_bottom(g, Action::Suicide(SuicideAction::new(m, false)));
    add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
    for k in 0..2 {
        let hp = g.mons.get(m).c.hp;
        let r = child(g, k, hp);
        debug_assert!(
            crate::monsters::spawns(g.mons.get(m).id).contains(&g.mons.get(r).id),
            "a split's child is in its class's `spawns` (MonsterGroup::reserve_spawns)"
        );
        g.mons.detach(r);
        add_to_bottom(g, Action::SpawnMonster(SpawnMonsterAction::new(r, None)));
    }
    add_to_bottom(g, Action::CanLose(CanLoseAction::new()));
}

/// The split trigger of the large slimes' (and Slime Boss's) `damage` override, after
/// `super.damage(info)` (J:monsters/exordium/AcidSlime_L.java:138-144): a monster not dying, at
/// or below half its max HP (`(float) currentHealth <= (float) maxHealth / 2.0F`, javap-checked),
/// whose next move is not already SPLIT and whose split has not triggered: `setMove(SPLIT_NAME,
/// SPLIT, UNKNOWN)` and `createIntent()` at once, then a `TextAboveCreatureAction` (cosmetic) and
/// `SetMoveAction` to SPLIT at the bottom. Returns whether it fired (the caller sets its
/// `splitTriggered`; pass `false` for a class without the flag).
pub fn split_trigger(g: &mut Game, m: MonRef, split: i8, split_triggered: bool) -> bool {
    let mo = g.mons.get(m);
    let at_half = !mo.c.is_dying && (mo.c.hp as f32) <= (mo.c.max_hp as f32) / 2.0;
    if at_half {
        // Not Java (`crate::world`): `nextMove` is read below, which a world may have sampled.
        crate::world::mark_move_read(g, m);
    }
    if at_half && g.mons.get(m).next_move != split && !split_triggered {
        abstract_monster::set_move_named(g, m, split, Intent::Unknown);
        abstract_monster::create_intent(g, m);
        add_to_bottom(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
        add_to_bottom(
            g,
            Action::SetMove(SetMoveAction::new(m, split, Intent::Unknown)),
        );
        true
    } else {
        false
    }
}

/// The large slimes' `die()` after `super.die()` (J:monsters/exordium/AcidSlime_L.java:212-224,
/// SpikeSlime_L.java:169-181): nothing more while a `SpawnMonsterAction` is queued; otherwise,
/// once the group is basically dead in a `MonsterRoomBoss`, `onBossVictoryLogic()` and the SLIME
/// unlock and achievement (profile).
pub fn die_after_super(g: &mut Game, m: MonRef) {
    if g.am
        .actions
        .iter()
        .any(|a| matches!(a, Action::SpawnMonster(_)))
    {
        return;
    }
    if monster_group::are_monsters_basically_dead(g) && g.room.class == RoomClass::MonsterRoomBoss {
        abstract_monster::on_boss_victory_logic(g, m);
        // UnlockTracker.hardUnlockOverride("SLIME"), unlockAchievement("SLIME_BOSS"): profile
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/exordium/AcidSlime_L.java, J:actions/common/SpawnMonsterAction.java):
    //! the split's queue, the children while they are pending (and their `s<k>` references), and
    //! the list the smart positioning builds. Lockstep compares the outcome at the next decision;
    //! these pin the steps in between, which no decision shows.

    use super::*;
    use crate::canonical::dump::creature_ref;
    use crate::canonical::json::Value;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Large Slime combat that built an AcidSlime_L, at its first decision.
    fn acid_large_slime() -> Game {
        for seed in 0.. {
            let spec = CombatSpec::ironclad_starter(seed, EncounterId::LargeSlime);
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            if g.mons.list[0].id == ID {
                assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
                return g;
            }
        }
        unreachable!()
    }

    /// :136-145: at `(float) currentHealth <= (float) maxHealth / 2.0F` the next move becomes
    /// SPLIT at once (with its intent) and a `SetMoveAction` to SPLIT is queued; once
    /// `splitTriggered` is set, or while the next move is SPLIT, nothing more happens.
    #[test]
    fn the_split_triggers_at_half_hp_once() {
        let mut g = acid_large_slime();
        let m = g.mons.list[0].r;
        let me = Creature::Monster(m);
        g.mons.get_mut(m).c.max_hp = 65;
        g.core_mut(me).hp = 34;
        let n = g.am.actions.len();
        // 33 > 32.5: no split.
        let mut hit = DamageInfo::normal(Some(Creature::Player), 1);
        crate::monsters::damage(&mut g, m, &mut hit);
        assert_eq!(g.core(me).hp, 33);
        assert_ne!(g.mons.get(m).next_move, SPLIT);
        assert_eq!(g.am.actions.len(), n);
        // 32 <= 32.5: the split.
        crate::monsters::damage(&mut g, m, &mut hit);
        assert_eq!(g.core(me).hp, 32);
        let mo = g.mons.get(m);
        assert_eq!((mo.next_move, mo.intent), (SPLIT, Intent::Unknown));
        assert!(AcidSlimeL::f(&g, m).split_triggered);
        assert_eq!(g.am.actions.len(), n + 2);
        assert!(g.am.actions[n].is_cosmetic());
        match &g.am.actions[n + 1] {
            Action::SetMove(a) => assert_eq!(
                (
                    a.monster,
                    a.the_next_move,
                    a.the_next_intent,
                    a.the_next_damage
                ),
                (m, SPLIT, Intent::Unknown, -1)
            ),
            other => panic!("{other:?}"),
        }
        // Triggered: no second split.
        crate::monsters::damage(&mut g, m, &mut hit);
        assert_eq!(g.am.actions.len(), n + 2);
    }

    /// :110-126 and SpawnMonsterAction: the split's queue in Java order, the two children built
    /// at once with the slime's current HP and held outside the list (`s0`, `s1`), and after the
    /// queue drains the list `[child at saveX - 134, the dead slime, child at saveX + 134]`, each
    /// child with a rolled move (its intent shown at the next player turn).
    #[test]
    fn the_split_spawns_both_children_around_the_slime() {
        let mut g = acid_large_slime();
        let m = g.mons.list[0].r;
        g.mons.get_mut(m).c.hp = 30;
        g.mons.get_mut(m).next_move = SPLIT;
        let n = g.am.actions.len();
        AcidSlimeL::take_turn(&mut g, m);
        let classes: Vec<&str> = g.am.actions.iter().skip(n).map(|a| a.class()).collect();
        assert_eq!(
            classes,
            [
                "actions.unique.CannotLoseAction",
                "actions.animations.AnimateShakeAction",
                "actions.utility.HideHealthBarAction",
                "actions.common.SuicideAction",
                "actions.utility.WaitAction",
                "actions.utility.SFXAction",
                "actions.common.SpawnMonsterAction",
                "actions.common.SpawnMonsterAction",
                "actions.unique.CanLoseAction",
            ]
        );
        assert_eq!(g.mons.list.len(), 1);
        assert_eq!(g.mons.pending.len(), 2);
        let kids: Vec<MonRef> = g.mons.pending.iter().map(|k| k.r).collect();
        for (k, &r) in kids.iter().enumerate() {
            let kid = g.mons.get(r);
            assert_eq!(
                (kid.id, kid.c.hp, kid.c.max_hp),
                (MonsterId::AcidSlimeM, 30, 30)
            );
            assert!(g.mons.is_pending(r));
            assert_eq!(
                creature_ref(&g, Some(Creature::Monster(r))),
                Value::Str(format!("s{k}"))
            );
        }
        let x = |dx: f32| {
            use crate::generated::ui_consts::{WIDTH, X_SCALE};
            WIDTH as f32 * 0.75 + dx * X_SCALE
        };
        assert_eq!(g.mons.get(kids[0]).c.draw_x, x(-134.0));
        assert_eq!(g.mons.get(kids[1]).c.draw_x, x(134.0));
        assert_eq!(g.mons.get(m).move_.map(|mv| mv.next_move), Some(SPLIT));

        // Drain the queue (the split runs without input) and reach the next decision.
        g.am.turn_has_ended = true;
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let ids: Vec<(MonRef, bool)> = g.mons.list.iter().map(|mo| (mo.r, mo.c.is_dead)).collect();
        assert_eq!(ids, [(kids[0], false), (m, true), (kids[1], false)]);
        assert!(g.mons.pending.is_empty());
        assert!(!g.room.cannot_lose && !g.room.is_battle_over);
        for &r in &kids {
            let kid = g.mons.get(r);
            assert_eq!(kid.move_history.len(), 1, "one rollMove at the spawn");
            assert_ne!(
                kid.intent,
                Intent::Debug,
                "showIntent ran at the player turn"
            );
        }
        // The slime died by SuicideAction: hp 0, no split move rolled after it (AcidSlime_L has no
        // RollMoveAction after the split).
        assert_eq!(g.mons.get(m).c.hp, 0);
        assert_eq!(g.mons.get(m).move_history.last(), Some(&SPLIT));
    }
}
