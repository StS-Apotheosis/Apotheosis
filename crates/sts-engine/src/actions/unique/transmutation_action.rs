//! Java: com/megacrit/cardcrawl/actions/unique/TransmutationAction.java   [CALLS(single)]
//!
//! Transmutation (an X-cost card, WhirlwindAction's pattern): `effect` random colorless cards
//! (`returnTrulyRandomColorlessCardInCombat`, a random generator: `docs/PORTING.md` step 7),
//! each upgraded when the card was and free this turn, into the hand through one
//! `MakeTempCardInHandAction(c, 1)` each, at the bottom; then all of `EnergyPanel.totalCount` is
//! spent unless the card was free. `effect` is `energyOnUse` (or `totalCount` for -1), plus 2
//! with Chemical X; `effect <= 0` does nothing, not even spend.

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::characters::abstract_player::{self, has_relic};
use crate::creature::Creature;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::generated::ui_consts::ACTION_DUR_XFAST;
use crate::helpers::card_library;

#[derive(Clone, Debug, PartialEq)]
pub struct TransmutationAction {
    pub base: ActionBase,
    pub free_to_play_once: bool,
    pub upgraded: bool,
    /// `AbstractPlayer p`.
    pub p: Creature,
    pub energy_on_use: i32,
}

impl TransmutationAction {
    /// `new TransmutationAction(p, upgraded, freeToPlayOnce, energyOnUse)` (:17-24):
    /// `ACTION_DUR_XFAST`, SPECIAL.
    pub fn new(upgraded: bool, free_to_play_once: bool, energy_on_use: i32) -> Self {
        TransmutationAction {
            base: ActionBase {
                duration: ACTION_DUR_XFAST,
                action_type: Some(ActionType::Special),
                ..ActionBase::default()
            },
            free_to_play_once,
            upgraded,
            p: Creature::Player,
            energy_on_use,
        }
    }
}

impl ActionClass for TransmutationAction {
    const CLASS: &'static str = "actions.unique.TransmutationAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("freeToPlayOnce", FieldType::Bool),
        FieldDecl::new("upgraded", FieldType::Bool),
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("energyOnUse", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:26-55). Each card is drawn, copied (`makeCopy()` of the pool's instance),
    /// upgraded and made free before its action is queued, so the draws all happen now.
    fn update(&mut self, g: &mut Game) {
        let mut effect = g.player.energy;
        if self.energy_on_use != -1 {
            effect = self.energy_on_use;
        }
        if has_relic(g, RelicId::ChemicalX) {
            // A Java int `+=`: wraps at i32::MAX.
            effect = effect.wrapping_add(2);
            // getRelic("Chemical X").flash(): cosmetic
        }
        if effect > 0 {
            for _ in 0..effect {
                let Some(id) = abstract_dungeon::return_truly_random_colorless_card_in_combat(g)
                else {
                    return;
                };
                let mut c = card_library::get_card_make_copy_in(g, id);
                if self.upgraded {
                    abstract_card::upgrade_in(g, abstract_card::CardAt::Value(&mut c));
                }
                abstract_card::set_cost_for_turn(&mut c, 0);
                let c = g.cards.push(c);
                let a = MakeTempCardInHandAction::new(g, c, 1);
                add_to_bottom(g, Action::MakeTempCardInHand(a));
            }
            if !self.free_to_play_once {
                // `p.energy.use(EnergyPanel.totalCount)`
                let e = g.player.energy;
                abstract_player::energy_use(g, e);
            }
        }
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.free_to_play_once),
            Value::Bool(self.upgraded),
            cx.creature(Some(self.p)),
            Value::Int(self.energy_on_use as i64),
        ]
    }
}
