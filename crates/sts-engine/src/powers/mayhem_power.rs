//! Java: com/megacrit/cardcrawl/powers/MayhemPower.java, with its anonymous action
//! `powers.MayhemPower$1` [CALLS(single)] ([`MayhemPower1`]).

use crate::actions::common::play_top_card_action::PlayTopCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{Action, ActionBase, ActionClass, Calls};
use crate::canonical::fields::{FieldDecl, NoFields};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::monsters::monster_group;
use crate::powers::{Power, PowerClass, PowerRef};

/// `MayhemPower`.
pub struct MayhemPower;

/// The generated id the class registers under (`PowerId::Mayhem`).
pub const ID: PowerId = PowerId::Mayhem;

/// `new MayhemPower(owner, amount)` (:16-23).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for MayhemPower {
    /// Everything it creates is ported: its anonymous action and PlayTopCardAction.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:35-47): `amount` anonymous actions at the bottom, each of which,
    /// when it runs, queues a PlayTopCardAction at a random live monster (drawn then).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        // flash: cosmetic
        let mut i = 0;
        while i < g.powers[p].amount {
            add_to_bottom(g, Action::MayhemPower1(MayhemPower1::new()));
            i += 1;
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-32): text
}

/// The anonymous action `MayhemPower.atStartOfTurn()` queues (:39-45), `powers.MayhemPower$1`.
/// Its one field is the synthetic `this$0` (the power), which the oracle does not dump and
/// `update()` never reads.
#[derive(Clone, Debug, PartialEq)]
pub struct MayhemPower1 {
    pub base: ActionBase,
}

impl MayhemPower1 {
    /// The implicit constructor: the `AbstractGameAction` field initialisers only.
    pub fn new() -> Self {
        MayhemPower1 {
            base: ActionBase::default(),
        }
    }
}

impl Default for MayhemPower1 {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionClass for MayhemPower1 {
    const CLASS: &'static str = "powers.MayhemPower$1";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:41-44): `PlayTopCardAction(getRandomMonster(null, true, cardRandomRng),
    /// false)` at the bottom (the target drawn now, on `cardRandomRng`; null when every monster
    /// is basically dead), then done.
    fn update(&mut self, g: &mut Game) {
        let m = monster_group::get_random_monster_card_random(g, None, true);
        let a = PlayTopCardAction::new(m.map(Creature::Monster), false);
        add_to_bottom(g, Action::PlayTopCard(a));
        self.base.is_done = true;
    }
}
