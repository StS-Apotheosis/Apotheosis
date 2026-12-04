//! Java: com/megacrit/cardcrawl/cards/purple/PressurePoints.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::trigger_marks_action::TriggerMarksAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::mark_power;

/// `PressurePoints`.
pub struct PressurePoints;

/// The generated id the class registers under (`CardId::PathToVictory`).
pub const ID: CardId = CardId::PathToVictory;

// `new PressurePoints()` (:18-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for PressurePoints {
    /// Everything it creates (a VFXAction slot, ApplyPowerAction, MarkPower,
    /// TriggerMarksAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-42).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        let target = m.map(Creature::Monster);
        if m.is_some() {
            // VFXAction(PressurePointEffect)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        // :40, `new MarkPower(m, this.magicNumber)`
        let owner = target.expect("Pressure Points targets an enemy");
        let pw = mark_power::new(owner, magic);
        let a = ApplyPowerAction::new(g, target, Some(Creature::Player), pw, magic);
        add_to_bottom(g, Action::ApplyPower(a));
        add_to_bottom(g, Action::TriggerMarks(TriggerMarksAction::new(c)));
    }

    /// `upgrade()` (:45-50).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:53-55): the constructor (`new`)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:cards/purple/PressurePoints.java:35-42; J:powers/watcher/MarkPower.java:31-35;
    //! J:actions/watcher/TriggerMarksAction.java:17-25): the Mark is applied, then every Mark of
    //! every monster loses its owner that much HP; a second play stacks the Mark and triggers
    //! it again. A card other than Pressure Points triggers nothing (no other class queues
    //! TriggerMarksAction in the jar, so lockstep cannot reach that branch).

    use crate::actions::Action;
    use crate::actions::watcher::trigger_marks_action::TriggerMarksAction;
    use crate::creature::{Creature, get_power};
    use crate::game::Game;
    use crate::generated::ids::{CardId, EncounterId, PowerId};
    use crate::input::{Input, apply_input};
    use crate::powers;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, DeckEntry, start_combat};
    use crate::trace::TraceOpts;

    fn fight(upgrades: i32) -> Game {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::JawWorm);
        spec.deck = vec![
            DeckEntry {
                id: CardId::PathToVictory,
                upgrades,
                misc: 0,
            };
            10
        ];
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    fn play(g: &mut Game) {
        let input = Input::Play {
            hand: 0,
            target: Some(0),
        };
        apply_input(g, input).unwrap();
        assert_eq!(run_until_decision(g), Decision::CombatTurn);
    }

    #[test]
    fn the_mark_is_applied_then_triggered_and_stacks() {
        let mut g = fight(0);
        let m = Creature::Monster(g.mons.list[0].r);
        let hp = g.mons.list[0].c.hp;
        play(&mut g);
        let mark = get_power(&g, m, PowerId::PathToVictoryPower).unwrap();
        assert_eq!(g.powers[mark].amount, 8);
        assert_eq!(g.mons.list[0].c.hp, hp - 8);
        play(&mut g);
        assert_eq!(g.powers[mark].amount, 16);
        assert_eq!(g.mons.list[0].c.hp, hp - 8 - 16);
    }

    #[test]
    fn another_card_triggers_no_mark() {
        let mut g = fight(0);
        play(&mut g);
        let m = Creature::Monster(g.mons.list[0].r);
        let mark = get_power(&g, m, PowerId::PathToVictoryPower).unwrap();
        g.am.actions.clear();
        let card = crate::cards::abstract_card::make_copy(CardId::DefendR, &mut g.ids);
        let other = g.cards.push(card);
        powers::trigger_marks(&mut g, mark, other);
        assert!(g.am.actions.is_empty());
        let pp = g.player.discard[0];
        powers::trigger_marks(&mut g, mark, pp);
        assert!(matches!(g.am.actions.back(), Some(Action::LoseHP(_))));
        // The action holds its calling card for the dump.
        let a = TriggerMarksAction::new(pp);
        assert_eq!(a.card, Some(pp));
    }

    /// `upgrade()` (:45-50): a Mark of 11, once.
    #[test]
    fn upgrade_adds_three_once() {
        let g = fight(1);
        let c = g.player.hand[0];
        assert_eq!(g.cards[c].magic, 11);
        let mut card = g.cards[c].clone();
        crate::cards::abstract_card::upgrade(&mut card);
        assert_eq!((card.magic, card.times_upgraded), (11, 1));
    }
}
