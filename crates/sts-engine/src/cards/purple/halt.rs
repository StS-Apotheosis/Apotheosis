//! Java: com/megacrit/cardcrawl/cards/purple/Halt.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::halt_action::HaltAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Halt`.
pub struct Halt;

/// The generated id the class registers under (`CardId::Halt`).
pub const ID: CardId = CardId::Halt;

// `new Halt()` (:18-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Halt {
    /// Everything it creates (HaltAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :36 the class's own applyPowers
        Self::apply_powers(g, c);
        // :37
        let card = &g.cards[c];
        let a = HaltAction::new(Some(Creature::Player), card.block, card.magic);
        add_to_bottom(g, Action::Halt(a));
    }

    /// `applyPowers()` (:41-49).
    /// The block with the Wrath extra goes through the base body into `magicNumber`, then the
    /// plain block does.
    fn apply_powers(g: &mut Game, c: CardRef) {
        let card = &mut g.cards[c];
        // :42-43
        card.base_block = card.base_block + 6 + card.times_upgraded * 4;
        card.base_magic = card.base_block;
        abstract_card::apply_powers_base(g, c); // :44 super.applyPowers()
        let card = &mut g.cards[c];
        card.magic = card.block; // :45
        card.is_magic_modified = card.is_block_modified; // :46
        card.base_block -= 6 + card.times_upgraded * 4; // :47
        abstract_card::apply_powers_base(g, c); // :48 super.applyPowers()
    }

    /// `upgrade()` (:52-59).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 1);
            // :56 `baseMagicNumber` only: `magicNumber` keeps its value until applyPowers
            card.base_magic = card.base_block + 6 + card.times_upgraded * 4;
            card.upgraded_magic = card.upgraded_block; // :57
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:62-64): the constructor (`new`)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:cards/purple/Halt.java): `upgrade()` writes `baseMagicNumber` and leaves
    //! `magicNumber` (:52-58); `applyPowers()` puts the Wrath block into `magicNumber` (:41-49);
    //! HaltAction adds it only in Wrath (J:actions/watcher/HaltAction.java:19-23).

    use crate::cards::abstract_card;
    use crate::characters::abstract_player::PlayerStance;
    use crate::game::Game;
    use crate::generated::ids::{CardId, EncounterId, StanceId};
    use crate::input::{Input, apply_input};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, DeckEntry, start_combat};
    use crate::trace::TraceOpts;

    /// A Cultist fight (its first move is Incantation: no attack) with ten Halts.
    fn fight(upgrades: i32) -> Game {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        spec.deck = vec![
            DeckEntry {
                id: CardId::Halt,
                upgrades,
                misc: 0,
            };
            10
        ];
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    /// `upgrade()` (:52-58): `baseMagicNumber` becomes 4 + 6 + 1 * 4 = 14 and `magicNumber`
    /// stays 9; `baseBlock` 4, `block` 3 until `applyPowers`. A second call changes nothing.
    #[test]
    fn upgrade_writes_the_base_magic_number_only() {
        let g = fight(0);
        let mut card = g.cards[g.player.draw[0]].clone();
        assert_eq!((card.base_magic, card.magic), (9, 9));
        assert_eq!((card.base_block, card.block), (3, 3));
        abstract_card::upgrade(&mut card);
        assert_eq!((card.base_magic, card.magic), (14, 9));
        assert_eq!((card.base_block, card.block), (4, 3));
        assert!(card.upgraded_magic && card.upgraded_block);
        abstract_card::upgrade(&mut card);
        assert_eq!((card.base_magic, card.magic, card.base_block), (14, 9, 4));
        assert_eq!(card.times_upgraded, 1);
    }

    /// The block a Halt gives: 3 (4 upgraded) outside Wrath; 3 + 9 (4 + 14) in Wrath.
    #[test]
    fn halt_adds_the_magic_number_in_wrath_only() {
        for (upgrades, stance, want) in [
            (0, StanceId::Neutral, 3),
            (0, StanceId::Wrath, 12),
            (1, StanceId::Neutral, 4),
            (1, StanceId::Wrath, 18),
            (1, StanceId::Calm, 4),
        ] {
            let mut g = fight(upgrades);
            g.player.stance = PlayerStance::of(stance);
            assert_eq!(g.player.c.block, 0);
            let play = Input::Play {
                hand: 0,
                target: None,
            };
            apply_input(&mut g, play).unwrap();
            assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
            assert_eq!(g.player.c.block, want, "{upgrades} {stance:?}");
            // `use` ran the class's applyPowers (:36): the played card shows both numbers.
            let c = *g.player.discard.last().unwrap();
            assert_eq!(
                (g.cards[c].block, g.cards[c].magic),
                if upgrades == 0 { (3, 9) } else { (4, 14) }
            );
        }
    }
}
