//! Java: com/megacrit/cardcrawl/cards/green/BulletTime.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::apply_bullet_time_action::ApplyBulletTimeAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::no_draw_power;

/// `BulletTime`.
pub struct BulletTime;

/// The generated id the class registers under (`CardId::BulletTime`).
pub const ID: CardId = CardId::BulletTime;

// `new BulletTime()` (:16-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for BulletTime {
    /// Everything it creates (ApplyPowerAction, NoDrawPower, ApplyBulletTimeAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-34).
    /// The four-argument `ApplyPowerAction` stacks by 1 (not by No Draw's own -1).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let nd = no_draw_power::new(Creature::Player);
        let a = ApplyPowerAction::new(g, p, p, nd, 1);
        add_to_bottom(g, Action::ApplyPower(a));
        add_to_bottom(g, Action::ApplyBulletTime(ApplyBulletTimeAction::new()));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
