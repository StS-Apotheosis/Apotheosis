//! Java: com/megacrit/cardcrawl/actions/watcher/ConjureBladeAction.java   [CALLS(single)]

use crate::actions::common::damage_all_enemies_action::int_list;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::cards::temp_cards::expunger;
use crate::characters::abstract_player::{self, has_relic};
use crate::creature::Creature;
use crate::damage_arrays::MultiDamage;
use crate::game::Game;
use crate::generated::ids::{CardId, RelicId};
use crate::generated::ui_consts::ACTION_DUR_XFAST;

/// `ConjureBladeAction` (a leaf action: `Action::ConjureBlade`).
#[derive(Clone, Debug, PartialEq)]
pub struct ConjureBladeAction {
    pub base: ActionBase,
    /// `int[] multiDamage` (:11).
    pub multi_damage: Option<MultiDamage>,
    /// `boolean freeToPlayOnce` (:12).
    pub free_to_play_once: bool,
    /// `AbstractPlayer p` (:13).
    pub p: Option<Creature>,
    /// `int energyOnUse` (:14).
    pub energy_on_use: i32,
}

impl ConjureBladeAction {
    /// `new ConjureBladeAction(p, freeToPlayOnce, energyOnUse)` (:16-22).
    pub fn new(p: Option<Creature>, free_to_play_once: bool, energy_on_use: i32) -> Self {
        ConjureBladeAction {
            base: ActionBase {
                duration: ACTION_DUR_XFAST,
                action_type: Some(ActionType::Special),
                ..ActionBase::default()
            },
            // the public `multiDamage` is never set: null
            multi_damage: None,
            free_to_play_once,
            p,
            energy_on_use,
        }
    }
}

impl LeafActionClass for ConjureBladeAction {
    /// Everything it creates (Expunger, MakeTempCardInDrawPileAction) is ported.
    const PORTED: bool = true;
}

impl ActionClass for ConjureBladeAction {
    const CLASS: &'static str = "actions.watcher.ConjureBladeAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 35 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("multiDamage", FieldType::IntList),
        FieldDecl::new("freeToPlayOnce", FieldType::Bool),
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("energyOnUse", FieldType::Int),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:25-44).
    fn update(&mut self, g: &mut Game) {
        // `EnergyPanel.totalCount`
        let mut effect = g.player.energy;
        if self.energy_on_use != -1 {
            effect = self.energy_on_use;
        }
        if has_relic(g, RelicId::ChemicalX) {
            // A Java int `+=`
            effect = effect.wrapping_add(2);
            // getRelic("Chemical X").flash(): cosmetic
        }
        // `new Expunger()`, then `setX(effect)`: a card in no pile, the action's template.
        let mut c = abstract_card::new_card(g, CardId::Expunger);
        expunger::set_x(&mut c, effect);
        let c = g.cards.push(c);
        let a = MakeTempCardInDrawPileAction::new4(c, 1, true, true);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
        if !self.free_to_play_once {
            // `p.energy.use(EnergyPanel.totalCount)`; no `effect > 0` guard here
            let e = g.player.energy;
            abstract_player::energy_use(g, e);
        }
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            int_list(cx, self.multi_damage),
            Value::Bool(self.free_to_play_once),
            cx.creature(self.p),
            Value::Int(self.energy_on_use as i64),
        ]
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/watcher/ConjureBladeAction.java:25-44;
    //! J:cards/tempCards/Expunger.java:34-43, :67-73): the branches lockstep cannot reach. A card
    //! queue item never carries `energyOnUse = -1` to ConjureBlade (`effect` is then
    //! `EnergyPanel.totalCount`), and `setX` only ever sees a new, unupgraded Expunger.

    use super::*;
    use crate::cards::abstract_card::{self, CardAt};
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g.am.actions.clear();
        g
    }

    fn made(g: &Game) -> crate::cards::CardRef {
        match g.am.actions.back() {
            Some(Action::MakeTempCardInDrawPile(m)) => {
                assert!(m.random_spot && m.auto_position && !m.to_bottom);
                m.card_to_make
            }
            a => panic!("{a:?}"),
        }
    }

    #[test]
    fn no_energy_on_use_takes_the_energy_and_spends_it() {
        let mut g = game();
        g.player.energy = 3;
        let mut a = ConjureBladeAction::new(Some(Creature::Player), false, -1);
        a.update(&mut g);
        assert!(a.base.is_done);
        let c = made(&g);
        assert_eq!((g.cards[c].magic, g.cards[c].base_magic), (3, 3));
        assert_eq!(g.player.energy, 0);
    }

    #[test]
    fn a_free_play_spends_nothing_and_zero_hits_still_make_the_card() {
        let mut g = game();
        g.player.energy = 2;
        let mut a = ConjureBladeAction::new(Some(Creature::Player), true, 0);
        a.update(&mut g);
        let c = made(&g);
        assert_eq!(g.cards[c].magic, 0);
        assert_eq!(g.player.energy, 2);
    }

    #[test]
    fn set_x_adds_one_when_upgraded_and_the_copy_keeps_the_hits() {
        let mut g = game();
        let mut card = abstract_card::new_card(&mut g, CardId::Expunger);
        abstract_card::upgrade(&mut card);
        expunger::set_x(&mut card, 4);
        assert_eq!((card.magic, card.base_magic), (5, 5));
        let c = g.cards.push(card);
        let copy = abstract_card::make_stat_equivalent_copy_in(&mut g, CardAt::Arena(c));
        assert_eq!((copy.magic, copy.base_magic, copy.upgraded), (5, 5, true));
        assert_eq!(copy.base_damage, g.cards[c].base_damage);
    }
}
