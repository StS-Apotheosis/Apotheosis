//! Java: com/megacrit/cardcrawl/monsters/exordium/Looter.java (and its anonymous actions
//! `Looter$1`, `Looter$2`). The A2/A7/A17 branches are ported literally and verified
//! by lockstep (the spec's `ascension`).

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
use crate::rng;
use crate::rooms::abstract_room;
use crate::site;

/// `Looter`.
pub struct Looter;

/// The generated id the class registers under (`MonsterId::Looter`).
pub const ID: MonsterId = MonsterId::Looter;

crate::java_fields! {
    /// J:monsters/exordium/Looter.java:35-48
    pub struct Fields {
        swipe_dmg: i32 = "swipeDmg",
        lunge_dmg: i32 = "lungeDmg",
        escape_def: i32 = "escapeDef",
        gold_amt: i32 = "goldAmt",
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
/// `LUNGE` (:42).
pub const LUNGE: i8 = 4;

/// `new Looter(x, y)` (:50-79); the monster joins the current group. The field initialisers
/// (`escapeDef = 6`, `slashCount = 0`, `stolenGold = 0`, :37, :47-48) run first; one
/// `monsterHpRng` draw (`setHp`).
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let placeholder = MonsterAi::Looter(Fields {
        swipe_dmg: 0,
        lunge_dmg: 0,
        escape_def: 6,
        gold_amt: 0,
        slash_count: 0,
        stolen_gold: 0,
    });
    g.mons.push_new(r, ID, 48, x, placeholder);
    // dialogX, dialogY: text position
    let gold_amt = if g.ascension_level >= 17 { 20 } else { 15 };
    Looter::f_mut(g, r).gold_amt = gold_amt;
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 46, 50);
    } else {
        abstract_monster::set_hp(g, r, 44, 48);
    }
    let (swipe, lunge) = if g.ascension_level >= 2 {
        (11, 14)
    } else {
        (10, 12)
    };
    let f = Looter::f_mut(g, r);
    f.swipe_dmg = swipe;
    f.lunge_dmg = lunge;
    let owner = Some(Creature::Monster(r));
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(owner, swipe));
    mo.damage.push(DamageInfo::normal(owner, lunge));
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

/// `playSfx()` (:143-152): one `SFXAction` at the bottom, its key picked by the unseeded
/// `MathUtils.random(2)` (the key is not kept).
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

impl MonsterClass for Looter {
    /// Everything it creates (ThieveryPower, the stealing `DamageAction`, `EscapeAction`,
    /// `SetMoveAction`, `GainBlockAction` and its two anonymous actions) is ported (T5).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("MUG", MUG),
        ("SMOKE_BOMB", SMOKE_BOMB),
        ("ESCAPE", ESCAPE),
        ("LUNGE", LUNGE),
    ];

    /// The A0 `getMove` leaves, in source order (the names behind `cov_leaf!`): `getMove`
    /// always picks MUG; the other moves are set by `takeTurn`.
    const AI_LEAVES: &'static [&'static str] = &["MUG"];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` runs once (the spawn's roll: MUG);
    /// every later move is `takeTurn`'s own set, at once or by a `SetMoveAction`, one of them
    /// behind an `aiRng` draw: [`Looter::script_after`]. No trigger sets a move.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): the sets of `takeTurn()` (:87-141). MUG: `slashCount`
    /// goes up; at 2, `aiRng.randomBoolean(0.5F)` picks SMOKE_BOMB or LUNGE, else MUG again (the
    /// first swipe's talk draw sets nothing). LUNGE: SMOKE_BOMB. SMOKE_BOMB: ESCAPE. ESCAPE: it
    /// is gone (the game sets ESCAPE once more on the escaping monster).
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            MUG => {
                Self::f_mut(g, m).slash_count += 1;
                if Self::f(g, m).slash_count == 2 {
                    if rng!(
                        g,
                        AiRng.random_boolean_chance(0.5),
                        site!("Looter#takeTurn")
                    ) {
                        abstract_monster::set_move_named(g, m, SMOKE_BOMB, Intent::Defend);
                    } else {
                        let lunge = g.mons.get(m).damage[1].base;
                        abstract_monster::set_move_dmg(g, m, LUNGE, Intent::Attack, lunge);
                    }
                } else {
                    let swipe = g.mons.get(m).damage[0].base;
                    abstract_monster::set_move_dmg(g, m, MUG, Intent::Attack, swipe);
                }
            }
            SMOKE_BOMB => abstract_monster::set_move_named(g, m, ESCAPE, Intent::Escape),
            LUNGE => {
                Self::f_mut(g, m).slash_count += 1;
                abstract_monster::set_move_named(g, m, SMOKE_BOMB, Intent::Defend);
            }
            _ => {}
        }
    }

    /// `usePreBattleAction()` (:82-84): `ApplyPowerAction(this, this, new ThieveryPower(this,
    /// goldAmt))`, the three-argument form (stack amount = the power's amount).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = thievery_power::new(me, Self::f(g, m).gold_amt);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:87-141). MUG: a `TalkAction` only on the first swipe and with
    /// `aiRng.randomBoolean(0.6F)` (the draw is skipped once `slashCount` > 0), `playSfx`, the
    /// attack animation, `Looter$1` (adds to `stolenGold`), the stealing `DamageAction`; after the
    /// second swipe `aiRng.randomBoolean(0.5F)` picks SMOKE_BOMB now (`setMove`) or LUNGE later
    /// (`SetMoveAction`), otherwise MUG again. SMOKE_BOMB: block `escapeDef`, then ESCAPE.
    /// ESCAPE: `room.mugged`, the smoke `VFXAction`, `EscapeAction`, ESCAPE again. LUNGE: like
    /// MUG with `damage[1]` and `Looter$2`, then SMOKE_BOMB.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            MUG => {
                if Self::f(g, m).slash_count == 0
                    && rng!(
                        g,
                        AiRng.random_boolean_chance(0.6),
                        site!("Looter#takeTurn")
                    )
                {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                }
                play_sfx(g);
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                add_to_bottom(g, Action::Looter1(Looter1::new(m)));
                let gold = Self::f(g, m).gold_amt;
                let a = DamageAction::new_steal_gold(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                    gold,
                );
                add_to_bottom(g, Action::Damage(a));
                Self::f_mut(g, m).slash_count += 1;
                if Self::f(g, m).slash_count == 2 {
                    if rng!(
                        g,
                        AiRng.random_boolean_chance(0.5),
                        site!("Looter#takeTurn")
                    ) {
                        abstract_monster::set_move_named(g, m, SMOKE_BOMB, Intent::Defend);
                    } else {
                        let lunge = g.mons.get(m).damage[1].base;
                        let a = SetMoveAction::new_dmg(m, LUNGE, Intent::Attack, lunge);
                        add_to_bottom(g, Action::SetMove(a));
                    }
                } else {
                    let swipe = g.mons.get(m).damage[0].base;
                    let a = SetMoveAction::new_dmg(m, MUG, Intent::Attack, swipe);
                    add_to_bottom(g, Action::SetMove(a));
                }
            }
            SMOKE_BOMB => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                let def = Self::f(g, m).escape_def;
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
            LUNGE => {
                play_sfx(g);
                Self::f_mut(g, m).slash_count += 1;
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateSlowAttack));
                add_to_bottom(g, Action::Looter2(Looter2::new(m)));
                let gold = Self::f(g, m).gold_amt;
                let a = DamageAction::new_steal_gold(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                    gold,
                );
                add_to_bottom(g, Action::Damage(a));
                abstract_monster::set_move_named(g, m, SMOKE_BOMB, Intent::Defend);
            }
            _ => {}
        }
    }

    /// `die()` (:166-182): the death sound, the shake animation and a talky speech bubble on the
    /// unseeded `MathUtils.randomBoolean(0.3F)` are cosmetic (the bubble's extra `deathTimer`
    /// only applies with FAST_MODE off); then any stolen gold goes to the room's rewards, and
    /// `super.die()`.
    fn die(g: &mut Game, m: MonRef) {
        let stolen = Self::f(g, m).stolen_gold;
        if stolen > 0 {
            abstract_room::add_stolen_gold_to_rewards(g, stolen);
        }
        abstract_monster::die(g, m, true);
    }

    /// `getMove(num)` (:185-187): always MUG, `damage[0]`.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        cov_leaf!(g, ID, 0);
        let swipe = g.mons.get(m).damage[0].base;
        abstract_monster::set_move_dmg(g, m, MUG, Intent::Attack, swipe);
    }
}

/// `Looter.this.stolenGold += Math.min(goldAmt, player.gold)`: the body both anonymous actions
/// share (J:monsters/exordium/Looter.java:98-101, 133-136).
fn add_stolen_gold(g: &mut Game, looter: MonRef) {
    let gold = g.player.c.gold;
    let f = Looter::f_mut(g, looter);
    f.stolen_gold = f.stolen_gold.wrapping_add(f.gold_amt.min(gold));
}

/// The anonymous action of MUG (J:monsters/exordium/Looter.java:96-102),
/// `monsters.exordium.Looter$1` [CALLS(single)]: no constructor body, so every base field keeps
/// its initialiser; its only field is the synthetic `this$0` (the Looter), which is not state.
#[derive(Clone, Debug, PartialEq)]
pub struct Looter1 {
    pub base: ActionBase,
    pub looter: MonRef,
}

impl Looter1 {
    pub fn new(looter: MonRef) -> Self {
        Looter1 {
            base: ActionBase::default(),
            looter,
        }
    }
}

impl ActionClass for Looter1 {
    const CLASS: &'static str = "monsters.exordium.Looter$1";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:98-101).
    fn update(&mut self, g: &mut Game) {
        add_stolen_gold(g, self.looter);
        self.base.is_done = true;
    }
}

/// The anonymous action of LUNGE (J:monsters/exordium/Looter.java:131-137),
/// `monsters.exordium.Looter$2` [CALLS(single)]: the same body as [`Looter1`].
#[derive(Clone, Debug, PartialEq)]
pub struct Looter2 {
    pub base: ActionBase,
    pub looter: MonRef,
}

impl Looter2 {
    pub fn new(looter: MonRef) -> Self {
        Looter2 {
            base: ActionBase::default(),
            looter,
        }
    }
}

impl ActionClass for Looter2 {
    const CLASS: &'static str = "monsters.exordium.Looter$2";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:133-136).
    fn update(&mut self, g: &mut Game) {
        add_stolen_gold(g, self.looter);
        self.base.is_done = true;
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/exordium/Looter.java, J:actions/common/DamageAction.java:93-111):
    //! the steal's clamps, the stolen-gold bookkeeping and where it goes when the Looter dies.
    //! Lockstep sees the player's gold; the room's STOLEN_GOLD reward is not dumped (rewards are
    //! M3), so these pin it.

    use super::*;
    use crate::actions::ActionClass;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game(gold: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Looter);
        spec.gold = gold;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let m = g.mons.list[0].r;
        (g, m)
    }

    /// :50-79 at A0 and :82-84: 15 gold per hit, swipe 10, lunge 12, block 6; Thievery 15.
    #[test]
    fn constructor_and_thievery() {
        let (g, m) = game(99);
        let f = Looter::f(&g, m);
        assert_eq!(
            (f.gold_amt, f.swipe_dmg, f.lunge_dmg, f.escape_def),
            (15, 10, 12, 6)
        );
        assert_eq!((f.slash_count, f.stolen_gold), (0, 0));
        let p = crate::creature::get_power(&g, Creature::Monster(m), thievery_power::ID).unwrap();
        assert_eq!(g.powers[p].amount, 15);
    }

    /// DamageAction.stealGold (:93-111), on the first call of a stealing hit: no gold, nothing;
    /// less gold than `goldAmount`, `goldAmount` drops to it and the gold to 0; else `goldAmount`
    /// is taken.
    #[test]
    fn steal_gold_clamps_to_the_players_gold() {
        for (gold, left, taken) in [(0, 0, 15), (9, 0, 9), (100, 85, 15)] {
            let (mut g, m) = game(gold);
            let mut a = DamageAction::new_steal_gold(
                &g,
                Some(Creature::Player),
                DamageInfoRef::MonsterMove { m, idx: 0 },
                15,
            );
            a.update(&mut g);
            assert_eq!(g.player.c.gold, left, "gold {gold}");
            assert_eq!(a.gold_amount, taken, "gold {gold}");
        }
    }

    /// `Looter$1`/`$2` (:98-101, :133-136) add `min(goldAmt, player.gold)` to `stolenGold`; `die()`
    /// (:177-179) adds a positive `stolenGold` to the room's STOLEN_GOLD reward (merging with an
    /// existing one, J:rooms/AbstractRoom.java:713-722), and nothing when it is 0.
    #[test]
    fn stolen_gold_goes_to_the_rewards_on_death() {
        let (mut g, m) = game(20);
        let mut a = Looter1::new(m);
        a.update(&mut g);
        assert!(a.base().is_done);
        assert_eq!(Looter::f(&g, m).stolen_gold, 15);
        g.player.c.gold = 4;
        Looter2::new(m).update(&mut g);
        assert_eq!(Looter::f(&g, m).stolen_gold, 19);
        abstract_room::add_stolen_gold_to_rewards(&mut g, 7);
        crate::monsters::die(&mut g, m);
        assert_eq!(abstract_room::stolen_gold_reward(&g), Some(26));
        assert_eq!(g.room.rewards.len(), 1, "one STOLEN_GOLD item, incremented");
        assert!(g.mons.get(m).c.is_dying);

        let (mut g, m) = game(20);
        crate::monsters::die(&mut g, m);
        assert_eq!(abstract_room::stolen_gold_reward(&g), None);
    }
}
