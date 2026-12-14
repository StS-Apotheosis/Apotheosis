//! Java: com/megacrit/cardcrawl/monsters/city/Mugger.java (and its anonymous actions `Mugger$1`,
//! `Mugger$2`; M5 track MC).
//!
//! The A2 damage, A7 HP and A17 gold and Smoke Bomb block are ported literally and verified by
//! lockstep at A0 and A20 (the spec's `ascension`). Unlike Looter, its sounds draw `aiRng`
//! (`playSfx` and `playDeathSfx`: `aiRng.random(2)`), its first Talk comes on the second swipe,
//! and its `takeTurn` never queues a RollMoveAction: every move after the first is set by
//! `setMove` or a SetMoveAction. The escape (ESCAPE) sets `room.mugged` and queues the
//! EscapeAction; the escape finalises at the next release point (R-ESCAPE).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::escape_action::EscapeAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::fields::FieldDecl;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::thievery_power;
use crate::rooms::abstract_room;
use crate::{rng, site};

/// `Mugger`.
pub struct Mugger;

/// The generated id the class registers under (`MonsterId::Mugger`).
pub const ID: MonsterId = MonsterId::Mugger;

crate::java_fields! {
    /// J:monsters/city/Mugger.java:35-46
    pub struct Fields {
        swipe_dmg: i32 = "swipeDmg",
        big_swipe_dmg: i32 = "bigSwipeDmg",
        gold_amt: i32 = "goldAmt",
        escape_def: i32 = "escapeDef",
        slash_count: i32 = "slashCount",
        stolen_gold: i32 = "stolenGold",
    }
}

/// `MUG` (:39).
pub const MUG: i8 = 1;
/// `SMOKE_BOMB` (:40).
pub const SMOKE_BOMB: i8 = 2;
/// `ESCAPE` (:41).
pub const ESCAPE: i8 = 3;
/// `BIGSWIPE` (:42).
pub const BIGSWIPE: i8 = 4;

/// `new Mugger(x, y)` (:48-77); the monster joins the current group. The field initialisers
/// (`escapeDef = 11`, `slashCount = 0`, `stolenGold = 0`, :38, :45-46) run first; `goldAmt` is set
/// before the one `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let ai = MonsterAi::Mugger(Fields {
        swipe_dmg: 0,
        big_swipe_dmg: 0,
        gold_amt: 0,
        escape_def: 11,
        slash_count: 0,
        stolen_gold: 0,
    });
    g.mons.push_new(r, ID, 52, x, ai);
    // dialogX, dialogY: text position
    let gold_amt = if g.ascension_level >= 17 { 20 } else { 15 };
    Mugger::f_mut(g, r).gold_amt = gold_amt;
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 50, 54);
    } else {
        abstract_monster::set_hp(g, r, 48, 52);
    }
    let (swipe, big_swipe) = if g.ascension_level >= 2 {
        (11, 18)
    } else {
        (10, 16)
    };
    let f = Mugger::f_mut(g, r);
    f.swipe_dmg = swipe;
    f.big_swipe_dmg = big_swipe;
    let owner = Some(Creature::Monster(r));
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(owner, swipe));
    mo.damage.push(DamageInfo::normal(owner, big_swipe));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

/// `playSfx()` (:145-152): `aiRng.random(2)` picks the sound key; one SFXAction either way.
fn play_sfx(g: &mut Game) {
    rng!(g, AiRng.random(2), site!("Mugger#playSfx"));
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

/// `playDeathSfx()` (:154-161): `aiRng.random(2)` picks the sound played (audio only).
fn play_death_sfx(g: &mut Game) {
    rng!(g, AiRng.random(2), site!("Mugger#playDeathSfx"));
}

/// The stealing `DamageAction(player, damage.get(idx), goldAmt)`.
fn steal(g: &mut Game, m: MonRef, idx: usize) {
    let gold = Mugger::f(g, m).gold_amt;
    let a = DamageAction::new_steal_gold(
        g,
        Some(Creature::Player),
        DamageInfoRef::MonsterMove { m, idx },
        gold,
    );
    add_to_bottom(g, Action::Damage(a));
}

impl MonsterClass for Mugger {
    /// Everything it creates (ThieveryPower, the stealing DamageAction, EscapeAction,
    /// SetMoveAction, GainBlockAction, SFXAction, its two anonymous actions, the Talk, VFX and
    /// slow-attack placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("MUG", MUG),
        ("SMOKE_BOMB", SMOKE_BOMB),
        ("ESCAPE", ESCAPE),
        ("BIGSWIPE", BIGSWIPE),
    ];

    /// The A0 `getMove` leaves (:176-178): `getMove` always picks MUG; `takeTurn` sets the rest.
    const AI_LEAVES: &'static [&'static str] = &["MUG"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll:
    /// MUG); every later move is `takeTurn`'s own set, at once or by a `SetMoveAction`, one of
    /// them behind an `aiRng` draw: [`Mugger::script_after`]. No trigger sets a move (`die`
    /// draws a sound from `aiRng` and sets nothing).
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()` (:85-143). MUG: `slashCount`
    /// goes up; at 2, `aiRng.randomBoolean(0.5F)` picks SMOKE_BOMB or BIGSWIPE, else MUG again.
    /// BIGSWIPE: SMOKE_BOMB. SMOKE_BOMB: ESCAPE. ESCAPE: it is gone (the game sets ESCAPE once
    /// more on the escaping monster). The turn's other `aiRng` draws (`playSfx`'s sound, the
    /// second swipe's talk) come before the coin and set nothing: they are left out, the coin's
    /// odds are the same after them.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            MUG => {
                Self::f_mut(g, m).slash_count += 1;
                if Self::f(g, m).slash_count == 2 {
                    if rng!(
                        g,
                        AiRng.random_boolean_chance(0.5),
                        site!("Mugger#takeTurn")
                    ) {
                        abstract_monster::set_move_named(g, m, SMOKE_BOMB, Intent::Defend);
                    } else {
                        let big = g.mons.get(m).damage[1].base;
                        abstract_monster::set_move_dmg(g, m, BIGSWIPE, Intent::Attack, big);
                    }
                } else {
                    let swipe = g.mons.get(m).damage[0].base;
                    abstract_monster::set_move_dmg(g, m, MUG, Intent::Attack, swipe);
                }
            }
            SMOKE_BOMB => abstract_monster::set_move_named(g, m, ESCAPE, Intent::Escape),
            BIGSWIPE => {
                Self::f_mut(g, m).slash_count += 1;
                abstract_monster::set_move_named(g, m, SMOKE_BOMB, Intent::Defend);
            }
            _ => {}
        }
    }

    /// `usePreBattleAction()` (:80-82): `ApplyPowerAction(this, this, new ThieveryPower(this,
    /// goldAmt))`, the three-argument form (stack amount = the power's amount).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = thievery_power::new(me, Self::f(g, m).gold_amt);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:85-143). MUG: `playSfx`; a TalkAction only on the second swipe and with
    /// `aiRng.randomBoolean(0.6F)` (drawn only when `slashCount` is 1); the slow attack,
    /// `Mugger$1` (adds to `stolenGold`), the stealing DamageAction with `damage.get(0)`;
    /// `slashCount++`; after the second swipe `aiRng.randomBoolean(0.5F)` picks SMOKE_BOMB now
    /// (`setMove`) or BIGSWIPE later (a SetMoveAction), otherwise MUG again (a SetMoveAction).
    /// SMOKE_BOMB: Block `escapeDef` (+6 at A17), then ESCAPE (a SetMoveAction). ESCAPE: a
    /// TalkAction, `room.mugged`, the smoke VFXAction, the EscapeAction, ESCAPE again. BIGSWIPE:
    /// `playSfx`, `slashCount++`, the slow attack, `Mugger$2`, the stealing DamageAction with
    /// `damage.get(1)`, then SMOKE_BOMB now (`setMove`). No RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            MUG => {
                play_sfx(g);
                if Self::f(g, m).slash_count == 1
                    && rng!(
                        g,
                        AiRng.random_boolean_chance(0.6),
                        site!("Mugger#takeTurn")
                    )
                {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                }
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                add_to_bottom(g, Action::Mugger1(Mugger1::new(m)));
                steal(g, m, 0);
                Self::f_mut(g, m).slash_count += 1;
                if Self::f(g, m).slash_count == 2 {
                    if rng!(
                        g,
                        AiRng.random_boolean_chance(0.5),
                        site!("Mugger#takeTurn")
                    ) {
                        abstract_monster::set_move_named(g, m, SMOKE_BOMB, Intent::Defend);
                    } else {
                        let big = g.mons.get(m).damage[1].base;
                        let a = SetMoveAction::new_dmg(m, BIGSWIPE, Intent::Attack, big);
                        add_to_bottom(g, Action::SetMove(a));
                    }
                } else {
                    let swipe = g.mons.get(m).damage[0].base;
                    let a = SetMoveAction::new_dmg(m, MUG, Intent::Attack, swipe);
                    add_to_bottom(g, Action::SetMove(a));
                }
            }
            SMOKE_BOMB => {
                let def = Self::f(g, m).escape_def;
                let def = if g.ascension_level >= 17 {
                    def + 6
                } else {
                    def
                };
                add_to_bottom(
                    g,
                    Action::GainBlock(GainBlockAction::new(Some(me), Some(me), def)),
                );
                add_to_bottom(
                    g,
                    Action::SetMove(SetMoveAction::new(m, ESCAPE, Intent::Escape)),
                );
            }
            ESCAPE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                g.room.mugged = true;
                // new SmokeBombEffect(hb.cX, hb.cY): held by the VFXAction, cosmetic
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                add_to_bottom(g, Action::Escape(EscapeAction::new(m)));
                add_to_bottom(
                    g,
                    Action::SetMove(SetMoveAction::new(m, ESCAPE, Intent::Escape)),
                );
            }
            BIGSWIPE => {
                play_sfx(g);
                Self::f_mut(g, m).slash_count += 1;
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                add_to_bottom(g, Action::Mugger2(Mugger2::new(m)));
                steal(g, m, 1);
                abstract_monster::set_move_named(g, m, SMOKE_BOMB, Intent::Defend);
            }
            _ => {}
        }
    }

    /// `die()` (:164-173): `playDeathSfx()` (one `aiRng` draw), the time scale and the shake
    /// animation (cosmetic); then any stolen gold goes to the room's rewards, and `super.die()`.
    fn die(g: &mut Game, m: MonRef) {
        play_death_sfx(g);
        let stolen = Self::f(g, m).stolen_gold;
        if stolen > 0 {
            abstract_room::add_stolen_gold_to_rewards(g, stolen);
        }
        abstract_monster::die(g, m, true);
    }

    /// `getMove(num)` (:176-178): always MUG, `damage.get(0)`.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        let swipe = g.mons.get(m).damage[0].base;
        abstract_monster::set_move_dmg(g, m, MUG, Intent::Attack, swipe);
    }
}

/// `Mugger.this.stolenGold += Math.min(goldAmt, player.gold)`: the body both anonymous actions
/// share (J:monsters/city/Mugger.java:97-98, 136-137).
fn add_stolen_gold(g: &mut Game, mugger: MonRef) {
    let gold = g.player.c.gold;
    let f = Mugger::f_mut(g, mugger);
    f.stolen_gold = f.stolen_gold.wrapping_add(f.gold_amt.min(gold));
}

/// The anonymous action of MUG (J:monsters/city/Mugger.java:94-100), `monsters.city.Mugger$1`
/// [CALLS(single)]: no constructor body, so every base field keeps its initialiser; its only
/// field is the synthetic `this$0` (the Mugger), which is not state. Its `update()` adds
/// `Math.min(goldAmt, player.gold)` to `Mugger.this.stolenGold`, as Looter's does.
#[derive(Clone, Debug, PartialEq)]
pub struct Mugger1 {
    pub base: ActionBase,
    pub mugger: MonRef,
}

impl Mugger1 {
    pub fn new(mugger: MonRef) -> Self {
        Mugger1 {
            base: ActionBase::default(),
            mugger,
        }
    }
}

impl ActionClass for Mugger1 {
    const CLASS: &'static str = "monsters.city.Mugger$1";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:96-99).
    fn update(&mut self, g: &mut Game) {
        add_stolen_gold(g, self.mugger);
        self.base.is_done = true;
    }
}

/// The anonymous action of BIGSWIPE (J:monsters/city/Mugger.java:133-139),
/// `monsters.city.Mugger$2` [CALLS(single)]: the same body as [`Mugger1`].
#[derive(Clone, Debug, PartialEq)]
pub struct Mugger2 {
    pub base: ActionBase,
    pub mugger: MonRef,
}

impl Mugger2 {
    pub fn new(mugger: MonRef) -> Self {
        Mugger2 {
            base: ActionBase::default(),
            mugger,
        }
    }
}

impl ActionClass for Mugger2 {
    const CLASS: &'static str = "monsters.city.Mugger$2";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:135-138).
    fn update(&mut self, g: &mut Game) {
        add_stolen_gold(g, self.mugger);
        self.base.is_done = true;
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/city/Mugger.java): the constructor's values, the `aiRng` draws of
    //! its sounds, the stolen-gold bookkeeping and the escape move.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A 2 Thieves combat at its first decision; the Mugger is second.
    fn game(ascension: i32, gold: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Thieves2);
        spec.ascension = ascension;
        spec.gold = gold;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let m = g.mons.list[1].r;
        assert_eq!(g.mons.get(m).id, ID);
        (g, m)
    }

    /// :48-82: the A0/A2/A7/A17 values; Thievery `goldAmt`.
    #[test]
    fn constructor_and_thievery() {
        for (asc, hp, (gold, swipe, big)) in [
            (0, 48..=52, (15, 10, 16)),
            (2, 48..=52, (15, 11, 18)),
            (7, 50..=54, (15, 11, 18)),
            (17, 50..=54, (20, 11, 18)),
        ] {
            let (g, m) = game(asc, 99);
            let mo = g.mons.get(m);
            assert!(hp.contains(&mo.c.max_hp), "A{asc}: {}", mo.c.max_hp);
            let f = Mugger::f(&g, m);
            assert_eq!(
                (f.gold_amt, f.swipe_dmg, f.big_swipe_dmg),
                (gold, swipe, big)
            );
            assert_eq!((f.escape_def, f.slash_count, f.stolen_gold), (11, 0, 0));
            let p = crate::creature::get_power(&g, Creature::Monster(m), thievery_power::ID);
            assert_eq!(g.powers[p.unwrap()].amount, gold);
        }
    }

    /// :85-112, :145-152: the first MUG draws `aiRng` once (`playSfx`), the second twice more
    /// besides the Talk's (`playSfx`, the 0.6 Talk roll, the 0.5 Smoke Bomb roll).
    #[test]
    fn mug_draws_ai_rng_for_its_sounds() {
        let (mut g, m) = game(0, 99);
        g.mons.get_mut(m).next_move = MUG;
        let c = g.rng.ai.counter;
        Mugger::take_turn(&mut g, m);
        assert_eq!(g.rng.ai.counter, c + 1);
        assert_eq!(Mugger::f(&g, m).slash_count, 1);
        let c = g.rng.ai.counter;
        Mugger::take_turn(&mut g, m);
        assert_eq!(g.rng.ai.counter, c + 3);
        assert_eq!(Mugger::f(&g, m).slash_count, 2);
    }

    /// :122-128: ESCAPE sets `room.mugged` and queues the EscapeAction and the ESCAPE
    /// SetMoveAction (no RollMoveAction).
    #[test]
    fn escape_marks_the_room_mugged() {
        let (mut g, m) = game(0, 99);
        g.mons.get_mut(m).next_move = ESCAPE;
        let before = g.am.actions.len();
        Mugger::take_turn(&mut g, m);
        assert!(g.room.mugged);
        let queued: Vec<&Action> = g.am.actions.iter().skip(before).collect();
        assert_eq!(queued.len(), 4);
        assert!(matches!(queued[2], Action::Escape(_)));
        assert!(matches!(queued[3], Action::SetMove(_)));
    }

    /// `Mugger$1`/`$2` (:96-99, :135-138) add `min(goldAmt, player.gold)` to `stolenGold`;
    /// `die()` (:164-173) draws `aiRng` once and adds a positive `stolenGold` to the room's
    /// STOLEN_GOLD reward.
    #[test]
    fn stolen_gold_goes_to_the_rewards_on_death() {
        let (mut g, m) = game(0, 20);
        let mut a = Mugger1::new(m);
        a.update(&mut g);
        assert!(a.base().is_done);
        assert_eq!(Mugger::f(&g, m).stolen_gold, 15);
        g.player.c.gold = 4;
        Mugger2::new(m).update(&mut g);
        assert_eq!(Mugger::f(&g, m).stolen_gold, 19);
        let c = g.rng.ai.counter;
        crate::monsters::die(&mut g, m);
        assert_eq!(g.rng.ai.counter, c + 1);
        assert_eq!(abstract_room::stolen_gold_reward(&g), Some(19));
        assert!(g.mons.get(m).c.is_dying);
    }
}
