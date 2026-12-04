//! Java: com/megacrit/cardcrawl/cards/purple/Tantrum.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, StanceId};
use crate::monsters::MonRef;

/// `Tantrum`.
pub struct Tantrum;

/// The generated id the class registers under (`CardId::Tantrum`).
pub const ID: CardId = CardId::Tantrum;

// `new Tantrum()` (:17-33): the constructor's values come from the jar dump (`CardDef`), its
// `shuffleBackIntoDrawPile = true` included (`Card::shuffle_back`, which UseCardAction reads).

impl CardClass for Tantrum {
    /// Everything it creates (DamageAction, ChangeStanceAction, WrathStance) is ported; its
    /// return to the draw pile is UseCardAction's (core).
    const PORTED: bool = true;

    /// `use(p, m)` (:36-42).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        // :37-39, `magicNumber` hits; each DamageInfo built from the card's values then
        let mut i = 0;
        while i < g.cards[c].magic {
            let card = &g.cards[c];
            let info = DamageInfo::new(
                Some(Creature::Player),
                card.damage,
                card.damage_type_for_turn,
            );
            let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
            add_to_bottom(g, Action::Damage(a));
            i += 1;
        }
        let a = ChangeStanceAction::new(StanceId::Wrath);
        add_to_bottom(g, Action::ChangeStance(a));
    }

    /// `upgrade()` (:45-50).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:53-55): the constructor (`new`)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:cards/purple/Tantrum.java:32, :36-42;
    //! J:actions/utility/UseCardAction.java:138-139): three hits, Wrath, and the card itself back
    //! into the draw pile at a random spot the player has not seen (`crate::know`, PORTING.md
    //! item 9: a hidden insert).

    use crate::characters::abstract_player::PlayerStance;
    use crate::game::Game;
    use crate::generated::ids::{CardId, EncounterId, StanceId};
    use crate::input::{Input, apply_input};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, DeckEntry, start_combat};
    use crate::trace::TraceOpts;

    fn fight(upgrades: i32) -> Game {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        spec.deck = vec![
            DeckEntry {
                id: CardId::Tantrum,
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
    fn tantrum_hits_enters_wrath_and_hides_itself_in_the_draw_pile() {
        let mut g = fight(0);
        let hp = g.mons.list[0].c.hp;
        let c = g.player.hand[0];
        assert!(g.cards[c].shuffle_back);
        let draw = g.player.draw.len();
        apply_input(
            &mut g,
            Input::Play {
                hand: 0,
                target: Some(0),
            },
        )
        .unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        // Three hits of 3, all dealt before the stance changes.
        assert_eq!(g.mons.list[0].c.hp, hp - 9);
        assert_eq!(g.player.stance, PlayerStance::of(StanceId::Wrath));
        assert!(g.player.draw.contains(&c));
        assert!(!g.player.discard.contains(&c));
        assert_eq!(g.player.draw.len(), draw + 1);
        assert!(!g.know.draw.is_known(c));
        g.know.draw.check(&g.player.draw).unwrap();
    }

    /// `upgrade()` (:45-50): four hits, once.
    #[test]
    fn upgrade_adds_a_hit_once() {
        let g = fight(1);
        let c = g.player.hand[0];
        assert_eq!(g.cards[c].magic, 4);
        let mut card = g.cards[c].clone();
        crate::cards::abstract_card::upgrade(&mut card);
        assert_eq!((card.magic, card.times_upgraded), (4, 1));
    }
}
