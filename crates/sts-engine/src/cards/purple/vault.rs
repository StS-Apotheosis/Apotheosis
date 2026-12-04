//! Java: com/megacrit/cardcrawl/cards/purple/Vault.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::press_end_turn_button_action::PressEndTurnButtonAction;
use crate::actions::watcher::skip_enemies_turn_action::SkipEnemiesTurnAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Vault`.
pub struct Vault;

/// The generated id the class registers under (`CardId::Vault`).
pub const ID: CardId = CardId::Vault;

// `new Vault()` (:18-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Vault {
    /// Ported in full (wave unit W-t29-31).
    const PORTED: bool = true;

    /// `use(p, m)` (:34-38).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        // :35 VFXAction(WhirlwindEffect): its queue slot.
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // :36
        add_to_bottom(g, Action::SkipEnemiesTurn(SkipEnemiesTurnAction::new()));
        // :37
        add_to_bottom(
            g,
            Action::PressEndTurnButton(PressEndTurnButtonAction::new()),
        );
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card); // :43
            abstract_card::upgrade_base_cost(card, 2); // :44
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:cards/purple/Vault.java:35-37): the turn ends from the card's own actions
    //! and the monsters do not act (no `MonsterStartTurnAction`, J:rooms/AbstractRoom.java:440;
    //! no `queueMonsters`, J:actions/GameActionManager.java:333; no monster
    //! `applyEndOfTurnPowers`, :368); the next start-of-turn block clears the flag (:389).

    use crate::cards::{CardRef, abstract_card};
    use crate::creature::{Creature, has_power};
    use crate::game::Game;
    use crate::generated::ids::{CardId, EncounterId, PowerId};
    use crate::input::{Input, apply_input};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, DeckEntry, start_combat};
    use crate::trace::TraceOpts;

    /// A Cultist fight (its first move is Incantation: it gains Ritual) with ten Vaults.
    fn fight(upgrades: i32) -> Game {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        spec.deck = vec![
            DeckEntry {
                id: CardId::Vault,
                upgrades,
                misc: 0,
            };
            10
        ];
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    #[test]
    fn vault_ends_the_turn_and_the_monsters_do_not_act() {
        let mut g = fight(0);
        let m = Creature::Monster(g.mons.list[0].r);
        let (turn, hp) = (g.am.turn, g.player.c.hp);
        let vault: CardRef = g.player.hand[0];
        assert_eq!(g.cards[vault].cost_for_turn, 3);
        apply_input(
            &mut g,
            Input::Play {
                hand: 0,
                target: None,
            },
        )
        .unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        // The next turn began, and the Cultist never took its Incantation.
        assert_eq!(g.am.turn, turn + 1);
        assert!(!has_power(&g, m, PowerId::Ritual));
        assert_eq!(g.player.c.hp, hp);
        assert!(!g.room.skip_monster_turn);
        assert!(!g.am.turn_has_ended);
        assert_eq!(g.player.hand.len(), 5);
        assert_eq!(g.player.energy, 3);
        // `exhaust = true` (:30): the played card is in the exhaust pile.
        assert_eq!(g.player.exhaust, vec![vault]);
        // An ordinary end of turn after it: the Cultist acts again.
        apply_input(&mut g, Input::End).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        assert_eq!(g.am.turn, turn + 2);
        assert!(has_power(&g, m, PowerId::Ritual));
    }

    /// `upgrade()` (:41-46): the base cost becomes 2, once.
    #[test]
    fn upgrade_lowers_the_cost_once() {
        let g = fight(1);
        let c = g.player.hand[0];
        assert!(g.cards[c].upgraded);
        assert_eq!((g.cards[c].cost, g.cards[c].cost_for_turn), (2, 2));
        let mut card = g.cards[c].clone();
        abstract_card::upgrade(&mut card);
        assert_eq!((card.cost, card.times_upgraded), (2, 1));
    }
}
